"""E588. Can a move forecast which kind of decision the other seat will take next?

Use CPU Torch from game/ with CUDA hidden and one BLAS thread. For each
of ppo-428-a, ppo-428-b, curve-a and curve-b, use the printed capture SHA256:
    python -B bench/neural/reply_forecast.py capture JOB
    python -B bench/neural/reply_forecast.py fit JOB SHA256
Only immutable training histories and their own Scratch parent enter the
probe. No fit, reply label, opposing action or outcome enters play.
"""
import argparse
from hashlib import file_digest, sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import tempfile

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from credit_risk import TABLES
from delta_probe import ROOT, SIDES, EXE, SIM, games, summarize
import delta_probe
from dual_report import require
import update_transfer as transfer


DEST = ROOT/'reply-e588'
KINDS = 128  # Policy.kind indices. Bin zero is illegal on live options.
CONTINUE = 12  # encode.ts kinds, one-based; only used for a sensitivity check.
SEED = 588


def distribution(logits, kinds, width=KINDS):
    """Collapse a full policy menu into probability mass by typed action kind."""
    require(logits.ndim == 2 and logits.shape == kinds.shape and kinds.dtype.kind in 'iu'
            and np.all((kinds >= 0) & (kinds < width)) and (kinds != 0).any(1).all()
            and np.isfinite(logits[kinds != 0]).all() and np.isneginf(logits[kinds == 0]).all(),
            'Illegal action kinds or inconsistent menu padding')
    p = np.exp(logits.astype(np.float64)-logits.max(1, keepdims=True))
    p /= p.sum(1, keepdims=True)
    mass = np.zeros((len(p), width), dtype=np.float64)
    np.add.at(mass, (np.arange(len(p))[:, None], kinds), p)
    return mass, p


def capture_lane(files, scores, folder, lane, net):
    """Use E547's readouts, sample split and E510/E516 checks, adding a soft response target."""
    rng = np.random.default_rng(SEED + lane)
    readouts, labels, draws, counts = [], [], [], []

    def before_policy(module, args):
        readouts.append(args[0].numpy())

    def after_forward(module, args, output):
        require(len(readouts) == 1, 'Expected one policy readout per forward')
        readout = readouts.pop()
        kinds = args[2][:, :, 1].numpy()
        size = np.count_nonzero(kinds, axis=1)
        active = size > 1
        if active.any():
            mass, p = distribution(output[0].numpy()[active], kinds[active])
            # A policy draw has the same menu and marginal as the choice,
            # unlike a forced swap or uniform replacement on a peaked menu.
            cdf = p.cumsum(1)
            cdf[np.arange(len(p)), size[active]-1] = 1.
            idx = (cdf <= rng.random((len(p), 1))).sum(1)
            require((idx < size[active]).all(), 'Resampled padding')
            labels.append(mass)
            draws.append(readout[active][np.arange(len(p)), idx])
            counts.append(size[active])

    with (net.policy.register_forward_pre_hook(before_policy),
          net.register_forward_hook(after_forward)):
        data, receipt = delta_probe.capture(files, scores, folder, lane, net)
    require(not readouts and np.array_equal(np.concatenate(counts), data['count']),
            'Reply and actor rows differ')
    del data['shuffled']
    data.update(draw=np.concatenate(draws)-data['mean'], mass=np.concatenate(labels))
    return data, receipt


def capture(job, path):
    import torch
    import model
    with EXE.open('rb') as stream:
        require(file_digest(stream, 'sha256').hexdigest() == SIM, 'Changed E509 simulator')
    scores = (ROOT/'update-e510'/f'{job}-1.npz').read_bytes()
    require(sha256(scores).hexdigest() == TABLES[job], 'Changed E510/E516 scores')
    files = transfer.inputs(job, ROOT)
    raw = files['scratch.pt']
    schema = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
    net, state = model.load(BytesIO(raw), schema, 'cpu')
    require(state['metadata']['teacher_free'] is True and schema['profile'] == 'manual-compact-9-pass'
            and net.value_context is None and net.kind.num_embeddings == KINDS, 'Wrong Scratch parent')
    net.eval().requires_grad_(False)
    rows, receipts = {}, []
    with (torch.inference_mode(), tempfile.TemporaryDirectory(dir=DEST) as temp,
          np.load(BytesIO(scores), allow_pickle=False) as data):
        require(data['job'].item() == job and data['archive'].item() == transfer.JOBS[job]
                and tuple(data['fields']) == transfer.FIELDS and data['exe'].item() == SIM
                and data['stride'].item() == 1, 'Inconsistent score metadata')
        for lane in (0, 1):
            data_lane, receipt = capture_lane(files, data[f'lane{lane}'], Path(temp), lane, net)
            rows.update({f'{lane}_{key}': val for key, val in data_lane.items()})
            receipts.append(receipt)
    with path.open('xb') as stream:
        np.savez(stream, job=job, parent=transfer.PARENT, scores=TABLES[job], simulator=SIM,
                 receipts=json.dumps(receipts, allow_nan=False), **rows)
    with path.open('rb') as stream:
        print(job, file_digest(stream, 'sha256').hexdigest(), flush=True)


PENALTY = .1
SHRINK = 100.


def labels(data):
    """An opponent reply occurs iff the *next voluntary row in this game* changes seat."""
    game, seat, z, mass = (data[k] for k in ('game', 'seat', 'z', 'mass'))
    n = len(game)
    require(n and game.shape == seat.shape == z.shape == data['count'].shape == (n,)
            and np.isin(seat, (0, 1)).all() and np.isin(z, (-1, 1)).all()
            and np.all(data['count'] > 1) and mass.ndim == 2 and mass.shape[0] == n
            and (mass[:, 0] == 0).all() and (mass >= 0).all()
            and np.allclose(mass.sum(1), 1., atol=1e-10, rtol=0), 'Invalid voluntary reply histories')
    order = game.argsort(kind='stable')
    a, b = order[:-1], order[1:]
    same = game[a] == game[b]
    require(np.all((z[a[same]] != z[b[same]]) == (seat[a[same]] != seat[b[same]])),
            'Changed outcome within one game')
    switch = same & (seat[a] != seat[b])
    target = np.zeros_like(mass)
    target[:, 0] = 1.
    target[a[switch]] = mass[b[switch]]
    return target


def seat_rows(data, side):
    target = labels(data)
    ids = data['seat'] == side
    return dict(target=target[ids], live=target[ids, 0] == 0,
                **{k: data[k][ids] for k in ('game', 'z', 'v', 'context', 'mean', 'chosen', 'draw')})


def forecast(x, y, test):
    """Multinomial logit on fixed readouts with train-only normalization.

    The empirical kind frequencies set the untrained intercept. A half-count
    per kind leaves fixed positive probability for unseen classes. L2 acts on
    the slopes and the *change* in intercept. No validation targets are used.
    """
    import torch
    require(len(x) == len(y) and x.shape[1:] == test.shape[1:] and y.ndim == 2
            and len(x) and np.all(y >= 0) and np.allclose(y.sum(1), 1.), 'Invalid training targets')
    center = x.mean(0, dtype=float)
    spread = x.std(0, dtype=float).clip(min=1e-6)

    def design(data):
        scaled = np.clip((data-center)/spread, -8., 8.)
        return torch.from_numpy(np.column_stack([np.ones(len(data)), scaled]))

    counts = y.sum(0)
    prior = (counts+.5)/(len(y)+.5*len(counts))
    seen = counts > 0
    inputs = design(x)
    targets = torch.from_numpy(y[:, seen].astype(np.float64))
    offset = torch.from_numpy(np.log(prior[seen]))
    weights = torch.zeros((inputs.shape[1], len(offset)), dtype=torch.float64, requires_grad=True)
    fit = torch.optim.LBFGS([weights], max_iter=64, tolerance_grad=1e-7,
                            tolerance_change=1e-11, line_search_fn='strong_wolfe')

    def closure():
        fit.zero_grad(set_to_none=True)
        logp = (offset+inputs @ weights).log_softmax(1)
        loss = -(targets*logp).sum()/len(x) + PENALTY/2 * weights.square().sum()
        loss.backward()
        return loss

    fit.step(closure)
    require(float(closure().detach()) >= 0 and weights.grad.abs().max().item() < .0001,
            'Multinomial fit did not converge')
    pred = np.tile(np.log(prior), (len(test), 1))
    pred[:, seen] = ((offset+design(test) @ weights.detach()).log_softmax(1).numpy()
                     + np.log(prior[seen].sum()))
    require(np.isfinite(pred).all() and np.allclose(np.exp(pred).sum(1), 1.), 'Invalid reply probabilities')
    return pred


def losses(train, test):
    """Predict the soft label and, separately, score a downstream value correction.

    Estimate a training-only mean win-probability residual for each kind, shrunk
    toward zero. On test rows the correction uses only *predicted* reply mass.
    This simple link is diagnostic. It cannot establish a causal effect on wins.
    """
    require(not np.intersect1d(train['game'], test['game']).size, 'Repeated registration indices')
    target = train['target']
    residual = (target.T @ ((train['z']-train['v'])/2))/(target.sum(0)+SHRINK)
    label = test['target']
    win, base = (test['z']+1)/2., (test['v']+1)/2.
    scores = dict(current_brier=(win-base)**2)
    other = np.arange(label.shape[1])
    non_continue = (other > 0) & (other != CONTINUE)
    for name, added in (('menu', ()), ('chosen', ('chosen',)), ('draw', ('draw',))):
        keys = ('v', 'context', 'mean')+added
        x, other = (np.column_stack([d[k] for k in keys]) for d in (train, test))
        logp = forecast(x, target, other)
        # Only score the conditional log loss on actual replies. The zero
        # for a missing reply also makes the decomposition exact on all rows.
        replied = np.logaddexp.reduce(logp[:, 1:], axis=1)
        event_loss = -np.where(test['live'], replied, logp[:, 0])
        kind_loss = -(label[:, 1:]*(logp[:, 1:]-replied[:, None])).sum(1)
        scores[name+'_nll'] = -(label*logp).sum(1)
        scores[name+'_event'] = event_loss
        scores[name+'_kind'] = kind_loss
        require(np.allclose(event_loss+kind_loss, scores[name+'_nll']), 'Invalid likelihood partition')
        # Two post hoc diagnostics after E428 A. Is the signal only Continue?
        # Can we isolate the move's contribution from a poor intercept?
        rest = logp[:, non_continue]
        rest = rest-np.logaddexp.reduce(rest, axis=1)[:, None]
        scores[name+'_other_kind'] = -(label[:, non_continue]*rest).sum(1)
        delta = np.exp(logp) @ residual
        if name == 'menu':
            reference = delta
        scores[name+'_brier'] = (win-np.clip(base+delta, 0., 1.))**2
        scores[name+'_centered'] = (win-np.clip(base+(delta-reference), 0., 1.))**2
    for metric in ('nll', 'event', 'kind', 'other_kind', 'brier', 'centered'):
        for ref in ('menu', 'draw'):
            scores['chosen_minus_'+ref+'_'+metric] = scores['chosen_'+metric]-scores[ref+'_'+metric]
    require(all(np.isfinite(s).all() for s in scores.values()), 'Invalid reply score')
    return scores


def read(job, path, pin):
    require(not path.is_symlink() and 0 < path.stat().st_size < 256 << 20, 'Wrong capture file')
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed capture')
    with np.load(BytesIO(raw), allow_pickle=False) as archive:
        require(archive['job'].item() == job and archive['simulator'].item() == SIM
                and archive['scores'].item() == TABLES[job] and archive['parent'].item() == transfer.PARENT,
                'Wrong capture inputs')
        receipts = json.loads(archive['receipts'].item())
        lanes = []
        for i, receipt in enumerate(receipts):
            data = {k[2:]: archive[k] for k in archive if k.startswith(f'{i}_')}
            n = len(data['game'])
            require(receipt['replayed'] == 432 and receipt['games'] == games(i).tolist()
                    and n == receipt['choices'] and data['mass'].shape == (n, KINDS)
                    and all(np.array_equal(np.unique(data['game'][data['seat'] == s]), games(i))
                            for s in (0, 1))
                    and all(data[k].shape == (n, 192) and np.isfinite(data[k]).all()
                            for k in ('context', 'mean', 'chosen', 'draw')), 'Incomplete frozen readouts')
            lanes.append(data)
    require(len(lanes) == 2, 'Missing training or test lane')
    return lanes, receipts


def report(job, path, pin):
    lanes, receipts = read(job, path, pin)
    result = dict(job=job, archive=transfer.JOBS[job], parent=transfer.PARENT, captures=receipts,
                  scores=TABLES[job], simulator=SIM, pin=pin, penalty=PENALTY, shrink=SHRINK,
                  note='Both train-test directions, disjoint games by registration index. Conditional '
                  'reply-kind cross entropy is primary. All rows include no reply as bin zero. '
                  'Negative contrasts favor the actual choice. Intervals resample whole test games '
                  'within lane 4,000 times conditional on fitted models. FP32 policy on recorded '
                  'BF16 histories. Shared registrations across jobs. No estimate of playing strength. '
                  'After examining E428 A, add non-Continue conditional loss weighted by its target '
                  'mass per reply, and a residual correction centered against menu prediction.')
    for s, side in enumerate(SIDES):
        data = [seat_rows(d, s) for d in lanes]
        folds = [(test, losses(data[1-i], test)) for i, test in enumerate(data)]
        conditional = [(test, {k: v for k, v in values.items() if k.endswith('_kind')})
                       for test, values in folds]
        overall = [(test, {k: v for k, v in values.items() if not k.endswith('_kind')})
                   for test, values in folds]
        result[side] = dict(replies=summarize(conditional, primary=True),
                            all=summarize(overall, primary=False))
    return result


def main():
    import torch
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices=('capture', 'fit'))
    parser.add_argument('job', choices=tuple(TABLES))
    parser.add_argument('pin', nargs='?')
    args = parser.parse_args()
    DEST.mkdir(exist_ok=True)
    require(DEST.absolute() == DEST.resolve(), 'Unsafe output directory')
    path = DEST/f'{args.job}.npz'
    if args.mode == 'capture':
        require(args.pin is None and not path.exists(), 'Expected new capture')
        capture(args.job, path)
    else:
        require(args.pin and not path.with_suffix('.report.json').exists(), 'Expected a pin and fresh output')
        result = report(args.job, path, args.pin)
        with path.with_suffix('.report.json').open('x') as stream:
            json.dump(result, stream, allow_nan=False, indent=2)


if __name__ == '__main__':
    main()
