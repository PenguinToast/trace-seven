"""Can a sampled move predict the acting seat's future representation?

From game/ use CPU Torch, one BLAS thread and
python -B bench/neural/latent_forecast.py. Requires both frozen E547 tables
and the original E428 A archive. No simulator, optimizer or policy updates.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from delta_probe import JOB, ROOT, RIDGE, SIDES, games, summarize
from dual_report import require
from readout_direction import PINS
import update_transfer as transfer


def critic():
    """Use the actual nonlinear head frozen before the two training lanes diverged."""
    import torch
    import model
    torch.set_num_threads(1)
    raw = transfer.inputs(JOB, ROOT)['scratch.pt']
    spec = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
    net, state = model.load(BytesIO(raw), spec, 'cpu')
    require(state['metadata']['teacher_free'] is True and spec['profile'] == 'manual-compact-9-pass'
            and net.value_context is None, 'Expected the compact Scratch parent')
    head = net.value.eval().requires_grad_(False)

    @torch.inference_mode()
    def value(x, seat):
        return head(torch.as_tensor(x, dtype=torch.float32, device='cpu'))[:, seat].numpy()

    return value


def load(folder, lane, value):
    path = folder/f'lane{lane}.npz'
    size, pin = PINS[lane]
    require(not path.is_symlink() and path.stat().st_size == size, 'Wrong E547 file')
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed E547 readouts')
    with np.load(BytesIO(raw), allow_pickle=False) as table:
        receipt = json.loads(table['receipt'].item())
        rows = {k: table[k] for k in ('game', 'seat', 'count', 'phase', 'z', 'v',
                                     'context', 'mean', 'chosen', 'shuffled')}
    n = receipt['choices']
    require(receipt['replayed'] == 432 and receipt['games'] == games(lane).tolist()
            and all(rows[k].shape == (n,) for k in ('game', 'seat', 'count', 'phase', 'z', 'v'))
            and all(rows[k].shape == (n, 192) and np.isfinite(rows[k]).all()
                    for k in ('context', 'mean', 'chosen', 'shuffled'))
            and np.isin(rows['seat'], (0, 1)).all() and np.isin(rows['z'], (-1, 1)).all()
            and (rows['count'] > 1).all(), 'Incomplete voluntary sample')
    for s in (0, 1):
        mask = rows['seat'] == s
        require(np.array_equal(np.unique(rows['game'][mask]), games(lane))
                and np.abs(value(rows['context'][mask], s)-rows['v'][mask]).max() < 1e-5,
                'Missing seat, wrong parent or changed critic')
    return rows


def pairs(data, seat, lag):
    """Use future voluntary contexts as labels only. Do not pad a finished game."""
    require(seat in (0, 1) and type(lag) is int and lag > 0 and (data['count'] > 1).all(),
            'Invalid seat, horizon or forced move')
    ids = np.flatnonzero(data['seat'] == seat)
    ids = ids[data['game'][ids].argsort(kind='stable')]
    ok = data['game'][ids[:-lag]] == data['game'][ids[lag:]]
    start, end = ids[:-lag][ok], ids[lag:][ok]
    require(len(start) and np.array_equal(data['z'][start], data['z'][end]), 'Missing or mixed trajectories')
    # live is the scoring subset for delta_probe.summarize, never a predictor.
    return dict(future=data['context'][end], future_value=data['v'][end],
                live=data['phase'][start] != data['phase'][end],
                **{k: data[k][start] for k in ('game', 'v', 'z', 'context', 'mean', 'chosen', 'shuffled')})


def forecast(x, y, test, penalty):
    """Ridge on train-standardized inputs with a separate intercept per output."""
    require(len(x) == len(y) and len(x) > 0 and x.shape[1:] == test.shape[1:]
            and np.isfinite(penalty) and penalty > 0, 'Invalid regression')
    x = x.astype(np.float64)
    mean, spread = x.mean(0), x.std(0).clip(min=1e-6)
    x = (x-mean)/spread
    center = y.mean(0, dtype=np.float64)
    gram = x.T @ x
    gram.flat[::len(gram)+1] += len(x)*penalty
    weights = np.linalg.solve(gram, x.T @ (y-center))
    return center + ((test-mean)/spread) @ weights


def losses(train, test, value, seat, penalty=RIDGE):
    require(not np.intersect1d(train['game'], test['game']).size, 'Repeated training games')
    delta = train['future'].astype(np.float64)-train['context']
    scale = delta.std(0).clip(min=1e-6)
    columns = dict(menu=(), chosen=('chosen',), shuffled=('shuffled',))
    metrics = dict(current_brier=((test['v']-test['z'])/2.)**2,
                   future_brier=((test['future_value']-test['z'])/2.)**2)
    for name, added in columns.items():
        keys = ('v', 'context', 'mean') + added
        x, other = (np.column_stack([r[k] for k in keys]) for r in (train, test))
        pred = test['context'] + forecast(x, delta, other, penalty)
        v = value(pred, seat)
        metrics[name+'_context'] = np.mean(((pred-test['future'])/scale)**2, axis=1)
        metrics[name+'_value'] = (v-test['future_value'])**2
        metrics[name+'_brier'] = ((v-test['z'])/2.)**2
    for score in ('context', 'value', 'brier'):
        for ref in ('menu', 'shuffled'):
            metrics['chosen_minus_'+ref+'_'+score] = metrics['chosen_'+score]-metrics[ref+'_'+score]
    require(all(np.isfinite(m).all() for m in metrics.values()), 'Invalid forecast')
    return metrics


def report():
    value = critic()
    data = [load(ROOT/'delta-e547', i, value) for i in (0, 1)]
    result = dict(job=JOB, parent=transfer.PARENT, captures=[pin for _, pin in PINS], penalty=RIDGE,
                  primary=2, note='Predict changes in frozen context across voluntary choices within one '
                  'seat. Exclude terminal tails. Score standardized squared error, frozen critic error '
                  'and outcome Brier. Negative contrasts favor the chosen move. Bootstrap 4,000 whole '
                  'game resamples within test lane, holding fits fixed. Phase changes are an offline '
                  'subset. Horizons one and eight are sensitivity checks. No causal or win-rate estimate.')
    for seat, name in enumerate(SIDES):
        result[name] = {}
        for lag in (2, 1, 8):
            lanes = [pairs(d, seat, lag) for d in data]
            folds = [(test, losses(lanes[1-i], test, value, seat)) for i, test in enumerate(lanes)]
            result[name][str(lag)] = dict(all=summarize(folds, primary=False),
                                          phase_changed=summarize(folds, primary=True))
    return result


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
