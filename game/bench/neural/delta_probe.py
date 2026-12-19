"""E547. Can a frozen chosen-action readout forecast the second value change?

Run from game/ with CPU Torch and one BLAS thread. No policy updates. The
E510 tables contain scalar scores only. Replay to observe the actual frozen
features, preserving all recurrent rows in each sampled game. In a fresh
.neural/delta-e547/ folder this writes the original probe.json and a
separate post hoc check for overfitting in sensitivity.json. Use
--save-captures to retain the two frozen readout tables as well.
"""
import argparse
from contextlib import ExitStack
from hashlib import file_digest, sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys
import tempfile

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import update_transfer as transfer


ROOT = Path('.neural')
JOB = 'ppo-428-a'
EXE = ROOT/'linux-e509/trace7-debug-windows.exe'
SIM = '6a782369f8063b4752c4b1abb6be57384061e376b85d322647a0a10256bead72'
SCORES = '7b5a31bee64766d21c0300b0bbf6ca06a260701c774058057f49d94870f56156'
RIDGE = .1
SIDES = ('corp', 'runner')


def games(lane):
    """Disjoint registration indices across training and test, spread across both pools."""
    require(lane in (0, 1), 'Unknown lane')
    return np.arange(4*lane, 430, 8)


def features(logits, counts, readout, picked, rng):
    """A random cyclic shift breaks the action link but preserves the current menu.

    Include identity shifts. A forced swap on binary menus would encode
    the original choice perfectly. Keep the policy mean as a state feature.
    """
    row = np.arange(len(counts))
    legal = np.arange(logits.shape[1]) < counts[:, None]
    require(readout.ndim == 3 and readout.shape[:2] == logits.shape == legal.shape
            and (counts > 1).all() and (counts <= logits.shape[1]).all()
            and picked.shape == counts.shape and picked.dtype.kind == 'i'
            and ((picked >= 0) & (picked < counts)).all()
            and np.isfinite(logits[legal]).all() and np.isneginf(logits[~legal]).all(),
            'Wrong menu or selected action')
    p = np.exp(logits - logits.max(1, keepdims=True))
    p /= p.sum(1, keepdims=True)
    mean = np.einsum('na,naw->nw', p, readout)
    shuffled = (picked+rng.integers(counts)) % counts
    return mean, readout[row, picked]-mean, readout[row, shuffled]-mean, p[row, picked]


def capture(files, scores, folder, lane, net):
    from native_forward import Forward
    from native_replay import replay
    path = folder/f'{lane}.json'
    for suffix in ('.json', '.choices.json', '.audit.json'):
        path.with_suffix(suffix).write_bytes(files[f'lane{lane}/0000'+suffix])
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    records = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    winners = np.array([SIDES.index(r['winner']) for r in records])
    positions = np.zeros(len(choices), dtype=int)
    keep = games(lane)
    include = np.zeros(len(choices), dtype=bool)
    include[keep] = True
    forward = Forward(net, None, len(choices), optimized=True)
    captured, rows = {}, []
    rng = np.random.default_rng(547 + lane)

    def hook(module, args):
        require(module not in captured and len(args) == 1, 'Unexpected readout')
        captured[module] = args[0].numpy()

    def observe(batch):
        batch = [b for b in batch if include[b['i']]]
        if not batch:
            return
        ids = np.array([b['i'] for b in batch])
        head = np.array([np.frombuffer(b['row'], dtype='<i2', count=8) for b in batch])
        require((head[:, 2:4] == [-1, 0]).all() and len(ids) == len(set(ids))
                and [SIDES[s] for s in head[:, 4]] == [b['side'] for b in batch], 'Unexpected policy frame')
        logits, value, *_ = forward.step(batch, bf16=False)
        context, readout = captured.pop(net.value), captured.pop(net.policy)
        picked = np.array([choices[i][positions[i]] for i in ids])
        positions[ids] += 1
        act = head[:, 1] > 1
        if not act.any():
            return
        mean, chosen, shuffled, prob = features(logits.numpy()[act], head[act, 1], readout[act], picked[act], rng)
        idx, seat = ids[act], head[act, 4]
        rows.append(dict(game=idx, seat=seat, count=head[act, 1], phase=head[act, 7],
                         z=np.where(winners[idx] == seat, 1, -1), v=value.numpy()[act], prob=prob,
                         context=context[act], mean=mean, chosen=chosen, shuffled=shuffled))

    with ExitStack() as stack:
        for module in (net.value, net.policy):
            stack.enter_context(module.register_forward_pre_hook(hook))
        audit = replay(path, EXE, observe=observe)
    require(audit['complete'] == 432 and not audit['recovered']
            and all(positions[i] == len(choices[i]) for i in keep), 'Incomplete independent replay')
    # Compare chronology within each game, independent of inference batch size.
    data = {k: np.concatenate([r[k] for r in rows]) for k in rows[0]}
    score = scores[np.isin(scores[:, 0], keep) & (scores[:, 2] > 1)]
    score = score[score[:, 0].argsort(kind='stable')]
    result = np.column_stack([data[k] for k in ('game', 'seat', 'count', 'phase', 'z', 'v', 'prob')])
    result = result[result[:, 0].argsort(kind='stable')]
    require(np.array_equal(result[:, :5], score[:, :5]), 'Changed E510 seat, order, menu or outcome')
    error = np.abs(result[:, 5:]-score[:, 5:7]).max(0)
    require(np.isfinite(error).all() and error.max() < .0001, 'Changed E510 FP32 forecasts '+str(error))
    print('lane', lane, 'games', len(keep), 'choices', len(result), 'FP32 errors', error, flush=True)
    return data, dict(games=keep.tolist(), replayed=audit['complete'], choices=len(result),
                      max_value_error=float(error[0]), max_probability_error=float(error[1]))


def readouts():
    import torch
    import model

    with EXE.open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == SIM, 'Wrong E509 simulator')
    files = transfer.inputs(JOB, ROOT)
    raw = files['scratch.pt']
    schema = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
    net, state = model.load(BytesIO(raw), schema, 'cpu')
    require(state['metadata']['teacher_free'] is True and schema['profile'] == 'manual-compact-9-pass'
            and net.value_context is None, 'Wrong Scratch parent or critic')
    net.eval().requires_grad_(False)
    scores = (ROOT/'update-e510'/f'{JOB}-1.npz').read_bytes()
    require(sha256(scores).hexdigest() == SCORES, 'Changed E510 scores')
    with (torch.inference_mode(), tempfile.TemporaryDirectory(dir=ROOT/'delta-e547') as temp,
          np.load(BytesIO(scores), allow_pickle=False) as data):
        require(data['job'].item() == JOB and data['archive'].item() == transfer.JOBS[JOB]
                and tuple(data['fields']) == transfer.FIELDS and data['exe'].item() == SIM
                and data['stride'].item() == 1, 'Inconsistent E510 score metadata')
        return [capture(files, data[f'lane{i}'], Path(temp), i, net) for i in range(2)]


def seat_rows(data, seat):
    from action_delta import HORIZON, targets
    require(HORIZON == 2 and seat in (0, 1) and (data['count'] > 1).all(),
            'Expected voluntary same-seat forecast')
    ids = np.flatnonzero(data['seat'] == seat)
    ids = ids[data['game'][ids].argsort(kind='stable')]
    game, v, z = (data[k][ids] for k in ('game', 'v', 'z'))
    groups, counts = np.unique(game, return_counts=True)
    require(len(groups) and np.array_equal(groups, np.unique(data['game'])), 'Missing seat in sample')
    delta = np.empty(len(ids), dtype=np.float64)
    live = np.zeros(len(ids), dtype=bool)
    start = 0
    for n in counts:
        end = start+n
        require(z[start] in (-1, 1) and (z[start:end] == z[start]).all(), 'Mixed outcomes in one game')
        delta[start:end] = targets(v[start:end], int(z[start]))
        live[start:start+max(0, n-HORIZON)] = True
        start = end
    return dict(game=game, v=v, z=z, delta=delta, live=live,
                **{k: data[k][ids] for k in ('context', 'mean', 'chosen', 'shuffled')})


def ridge(x, y, test, penalty):
    """Fixed penalty on training-standardized features, free intercept."""
    require(len(x) == len(y) and len(x) and x.shape[1:] == test.shape[1:], 'Wrong forecast inputs')
    x = x.astype(np.float64)
    center, scale = x.mean(0), x.std(0).clip(min=1e-6)
    x = (x-center)/scale
    gram = x.T @ x
    gram.flat[::len(gram)+1] += penalty*len(x)
    weights = np.linalg.solve(gram, x.T @ (y-y.mean()))
    pred = y.mean() + ((test-center)/scale) @ weights
    require(np.isfinite(pred).all(), 'Non-finite delta prediction')
    return pred


def losses(train, test, penalty=RIDGE):
    """Every model fits the same outcome-padded delta. Score its implied win probability."""
    require(not np.intersect1d(train['game'], test['game']).size, 'Repeated registration indices')
    names = dict(state=('v', 'context'), menu=('v', 'context', 'mean'),
                 chosen=('v', 'context', 'mean', 'chosen'), shuffled=('v', 'context', 'mean', 'shuffled'))
    metrics = {}
    for name in ('unchanged', *names):
        if name == 'unchanged':
            pred = np.zeros(len(test['v']))
        else:
            x, other = (np.column_stack([d[k] for k in names[name]]) for d in (train, test))
            pred = ridge(x, train['delta'], other, penalty)
        metrics[name+'_mse'] = (pred-test['delta'])**2
        metrics[name+'_brier'] = ((np.clip(test['v']+pred, -1, 1)-test['z'])/2)**2
    for metric in ('mse', 'brier'):
        for ref in ('state', 'menu', 'shuffled', 'unchanged'):
            metrics['chosen_minus_'+ref+'_'+metric] = metrics['chosen_'+metric]-metrics[ref+'_'+metric]
    return metrics


def summarize(folds, *, primary):
    """Common whole-game bootstrap draws within each held-out lane, conditional on the fits."""
    rng = np.random.default_rng(547)
    boot = None
    games = []
    names = tuple(folds[0][1])
    for test, metrics in folds:
        require(tuple(metrics) == names, 'Different fold metrics')
        mask = test['live'] if primary else np.ones(len(test['live']), dtype=bool)
        _, idx = np.unique(test['game'][mask], return_inverse=True)
        require(len(idx), 'No test decisions')
        counts = np.bincount(idx)
        totals = np.column_stack((counts, *(np.bincount(idx, weights=a[mask]) for a in metrics.values())))
        games.append(totals)
        n = len(counts)
        sample = rng.multinomial(n, np.full(n, 1/n), size=4000) @ totals
        boot = sample if boot is None else boot+sample
    by_lane = np.array([v.sum(0) for v in games])
    values = np.vstack((by_lane.sum(0), by_lane, boot))
    values = values[:, 1:]/values[:, :1]
    game_mean = np.vstack([v[:, 1:]/v[:, :1] for v in games]).mean(0)
    result = dict(games=sum(map(len, games)), choices=int(by_lane[:, 0].sum()),
                  lane_choices=by_lane[:, 0].astype(int).tolist())
    for key, row, avg in zip(names, values.T, game_mean, strict=True):
        result[key] = dict(mean=float(row[0]), game_mean=float(avg), lanes=row[1:1+len(folds)].tolist(),
                           paired95=np.quantile(row[1+len(folds):], [.025, .975]).tolist())
    return result


def report(captures, penalty=RIDGE):
    require(len(captures) == 2, 'Expected two independent lanes')
    require(np.isfinite(penalty) and penalty > 0, 'Expected a positive ridge penalty')
    result = dict(job=JOB, archive=transfer.JOBS[JOB], parent=transfer.PARENT, scores=SCORES,
                  simulator=SIM, ridge=penalty, captures=[r for _, r in captures],
                  note='Train on one whole lane, test on the other in both directions. '
                  'Terminal fill in training and all, excluded in primary. Choice-weighted means. '
                  'Paired 95% bootstrap intervals resample games within test lane with fits fixed. '
                  'Negative differences favor the chosen readout. Frozen CPU FP32 replay.')
    for seat, side in enumerate(SIDES):
        pair = [seat_rows(data, seat) for data, _ in captures]
        folds = [(test, losses(pair[1-i], test, penalty)) for i, test in enumerate(pair)]
        result[side] = dict(primary=summarize(folds, primary=True), all=summarize(folds, primary=False))
    return result


def sensitivity(captures):
    return dict(note='Post hoc stronger regularization on the same games as the primary probe. '
                     'Exploratory only, with no adjustment for multiple comparisons.',
                reports=[report(captures, penalty) for penalty in (1., 10.)])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--save-captures', action='store_true')
    args = parser.parse_args()
    os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    import torch
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    out = ROOT/'delta-e547'
    out.mkdir(exist_ok=True)
    require(out.resolve() == out.absolute() and not (out/'probe.json').exists()
            and not (out/'sensitivity.json').exists(), 'Expected fresh local output')
    paths = [out/f'lane{i}.npz' for i in range(2)]
    if args.save_captures:
        require(not any(p.exists() for p in paths), 'Refusing to replace captures')
    captures = readouts()
    if args.save_captures:
        for path, (rows, receipt) in zip(paths, captures, strict=True):
            with path.open('xb') as f:
                np.savez(f, receipt=json.dumps(receipt), **rows)
    result = report(captures)
    with (out/'probe.json').open('x') as f:
        json.dump(result, f, allow_nan=False, indent=2)
    with (out/'sensitivity.json').open('x') as f:
        json.dump(sensitivity(captures), f, allow_nan=False, indent=2)
    print(json.dumps({s: result[s]['primary'] for s in SIDES}, allow_nan=False, indent=2))
