"""Offline walk-forward test of an extra, detached value-head pass.

From game/ run python -IB bench/neural/critic_refresh.py with CPU Torch.
Use only E769's independently accepted moves and pre-update weights. Values
are FP32 reconstructions, not the BF16 scores originally used for sampling.
No actor update, new game, checkpoint write or policy-strength claim.

Each fold starts from the next archived head and fits only its predecessor's
cached contexts. Discard the fitted copy after scoring the next rotation.
Measure terminal Brier at voluntary choices. Lower is better. Group by the
original P(win) in 20-point bins. The secondary target_delta is the change in
mean squared error on the original [-1,1] lambda returns. Paired intervals
resample whole games with fits held fixed, so they do not cover fit variance.
"""
from copy import deepcopy
from dataclasses import dataclass
from io import BytesIO
import json
from pathlib import Path
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
from learning import Sequence, credit
import model
from native_forward import Forward
from native_replay import replay
import tail_pairs


SEATS = ('corp', 'runner')
GAMES = 432
SAMPLE = 54


@dataclass(frozen=True)
class Tape:
    arm: str
    rotation: int
    seed: str
    hashes: frozenset


def inputs(arm, rotation):
    path, weight, seed, chance = tail_pairs.inputs(arm, rotation)
    raw = weight.read_bytes()
    report = (tail_pairs.ROOT/'trained.json').read_bytes()
    require(digest(report) == tail_pairs.REPORT
            and digest(raw) == json.loads(report)['learners'][arm]['checkpoints'][rotation-1],
            'Changed pre-update checkpoint')
    spec = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
    net, state = model.load(BytesIO(raw), spec, 'cpu')
    meta = state['metadata']
    require(meta['teacher_free'] is True and meta['games'] == rotation * GAMES
            and meta['resume']['next_iteration'] == rotation and meta['resume']['config']['seed'] == seed
            and spec['profile'] == 'manual-compact-9-pass' and net.value_context is None,
            'Wrong learner, rotation or critic')
    audit = json.loads(path.with_suffix('.audit.json').read_bytes())
    require(audit['streamed'] and not audit['disputed'] and not audit['replayed'], 'Unexpected repair')
    checked = audit['checked']
    hashes = frozenset(r['digest'] for r in checked)
    require(len(checked) == len(hashes) == GAMES, 'Duplicate or missing accepted game')
    return Tape(arm, rotation, chance, hashes), path, checked, net.eval().requires_grad_(False)


def check_pair(previous, current):
    require(previous.arm == current.arm and current.rotation == previous.rotation + 1
            and previous.seed != current.seed and previous.hashes.isdisjoint(current.hashes),
            'Expected adjacent, disjoint rotations of a single learner')


def targets(game, side, count, value, outcome):
    """Use production credit, in chronological order within each seat's game."""
    result = np.empty(len(value), dtype=np.float32)
    streams = 2 * game + side
    for key in np.unique(streams):
        ids = np.flatnonzero(streams == key)
        require(np.all(outcome[ids] == outcome[ids[0]]), 'Inconsistent seat outcome')
        seq = Sequence([(None, int(k)) for k in count[ids]], int(outcome[ids[0]]),
                       [(None, float(v)) for v in value[ids]])
        credit(seq, .8, .95)
        result[ids] = seq.returns
    return result


def sample(arm, rotation):
    # A single fixed permutation assigns different slots to consecutive
    # rotations. No stratification by winner, trajectory length or forecast.
    require(arm in ('a', 'b') and rotation in tail_pairs.UPDATES, 'Invalid E769 fold')
    offset = (rotation - tail_pairs.UPDATES.start) * SAMPLE
    return np.random.default_rng(769 + 'ab'.index(arm)).permutation(GAMES)[offset:offset + SAMPLE]


def capture(tape, path, checked, net):
    keep = sample(tape.arm, tape.rotation)
    selected = set(keep)
    forward = Forward(net, None, GAMES, optimized=True)
    features, batches = [], []

    def observe(batch):
        rows = [r for r in batch if r['i'] in selected]
        if not rows:
            return
        header = np.stack([np.frombuffer(r['row'], '<i2', 5) for r in rows])
        require((header[:, 2:4] == [-1, 0]).all()
                and [SEATS.index(r['side']) for r in rows] == header[:, 4].tolist(),
                'Changed pre-action observation')
        _, value, *_ = forward.step(rows, bf16=False)
        context, = features
        features.clear()
        batches.append(dict(game=np.array([r['i'] for r in rows]), side=header[:, 4].astype(np.int64),
                            count=header[:, 1], value=value.numpy(), context=context))

    with net.value.register_forward_pre_hook(lambda _, args: features.append(args[0].numpy())):
        proof = replay(path, tail_pairs.EXE, observe=observe)
    require(proof['complete'] == GAMES and not proof['recovered'], 'Audit or recorded moves changed')
    rows = {k: np.concatenate([batch[k] for batch in batches]) for k in batches[0]}
    actual = np.bincount(rows['game'], minlength=GAMES)
    require(np.array_equal(actual[keep], [checked[i]['steps']-checked[i]['passes'] for i in keep]),
            'Incomplete seat history')
    winners = np.array([SEATS.index(r['winner']) for r in checked])
    rows['outcome'] = np.where(rows['side'] == winners[rows['game']], 1, -1)
    rows['target'] = targets(*(rows[k] for k in ('game', 'side', 'count', 'value', 'outcome')))
    return rows


def predict(head, rows):
    with torch.no_grad():
        x = torch.from_numpy(rows['context'])
        side = torch.from_numpy(rows['side'])
        value = head(x).gather(1, side[:, None]).squeeze(1).numpy()
    require(np.isfinite(value).all(), 'Nonfinite forecast')
    return value


def refresh(head, rows):
    """Train a private copy on only the preceding rotation, never the held-out one."""
    fitted = deepcopy(head).requires_grad_(True)
    rng = np.random.default_rng(769)
    sides = [rng.permutation(np.flatnonzero(rows['side'] == s)) for s in (0, 1)]
    n = min(map(len, sides))
    require(n > 0, 'Missing seat in fit')
    ids = np.column_stack([s[:n] for s in sides]).ravel()
    opt = torch.optim.AdamW(fitted.parameters(), lr=3e-5, weight_decay=0.)
    for start in range(0, len(ids), 1024):
        batch = ids[start:start+1024]
        x, side, y = (torch.from_numpy(rows[name][batch]) for name in ('context', 'side', 'target'))
        loss = (fitted(x).gather(1, side[:, None]).squeeze(1) - y).square().mean()
        opt.zero_grad(set_to_none=True)
        loss.backward()
        torch.nn.utils.clip_grad_norm_(fitted.parameters(), 1., error_if_nonfinite=True)
        opt.step()
    return fitted.requires_grad_(False), n


def rms(x):
    return float(np.sqrt(np.mean(x.astype(np.float64)**2)))


def score(rows, fitted):
    """The original forecasts define fixed bins and common bootstrap targets."""
    live = rows['count'] > 1
    prior = rows['value'][live].astype(np.float64)
    post = predict(fitted, rows)[live].astype(np.float64)
    result = {k: rows[k][live] for k in ('game', 'side', 'target', 'outcome')}
    return dict(**result, old=prior, new=post)


def summarize(data, mask, intervals=False):
    if not mask.any():
        return dict(games=0, choices=0)
    game, old, new, outcome, target = (data[k][mask] for k in ('game', 'old', 'new', 'outcome', 'target'))
    # P(win) = (1 + value) / 2.
    base, fit = ((x-outcome)**2 / 4 for x in (old, new))
    _, group = np.unique(game, return_inverse=True)
    count = np.bincount(group)
    row = dict(games=len(count), choices=len(old), archived=float(base.mean()), refreshed=float(fit.mean()),
               delta=float((fit-base).mean()), target_delta=float(((new-target)**2-(old-target)**2).mean()),
               rms_change=rms(new-old))
    if intervals:
        delta = np.bincount(group, fit-base)
        draw = np.random.default_rng(769).integers(len(count), size=(4000, len(count)))
        estimates = delta[draw].sum(1) / count[draw].sum(1)
        row['paired95'] = np.quantile(estimates, [.025, .975]).tolist()
    return row


def report(folds):
    data = {k: np.concatenate([v[k] + (i * GAMES if k == 'game' else 0)
                               for i, v in enumerate(folds)]) for k in folds[0]}
    bins = np.searchsorted([-.6, -.2, .2, .6], data['old'], side='right')
    return {seat: dict(total=summarize(data, data['side'] == s, True),
                       win_bins=[summarize(data, (data['side'] == s) & (bins == b)) for b in range(5)])
            for s, seat in enumerate(SEATS)}


def run(arm):
    folds = []
    before = last = None
    for rotation in tail_pairs.UPDATES:
        start = perf_counter()
        tape, path, checked, net = inputs(arm, rotation)
        stats = dict(arm=arm, rotation=rotation)
        if before is not None:
            check_pair(before, tape)
            # This bounds changes in the head on fixed inputs. Encoder drift
            # remains in the next-rotation test, using fresh recurrent states.
            drift = rms(predict(net.value, last)-last['value'])
            require(drift < .1, 'Stale head on prior contexts')
            fitted, per_seat = refresh(net.value, last)
            stats.update(prior_head_rms=drift, training_rows_per_seat=per_seat)
        current = capture(tape, path, checked, net)
        error = float(np.max(abs(predict(net.value, current)-current['value'])))
        require(error < 1e-5, 'Detached readout differs from the original forecast')
        if before is not None:
            folds.append(score(current, fitted))
            result = report(folds[-1:])
            stats.update({seat: result[seat]['total'] for seat in SEATS})
        before, last = tape, current
        print(json.dumps(dict(**stats, rows=len(current['value']), max_error=error,
                              seconds=perf_counter()-start), allow_nan=False), flush=True)
    print(json.dumps(dict(arm=arm, pooled=report(folds)), allow_nan=False), flush=True)
    return folds


if __name__ == '__main__':
    torch.set_num_threads(2)
    print(json.dumps(dict(pooled=report(run('a')+run('b'))), allow_nan=False))
