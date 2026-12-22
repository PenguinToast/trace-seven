"""E1323–24. Noise of paired plans and transfer to a fixed-size action head.

Run from operator game/ with one or two groups of four proof hashes, in
draw then learner order. Fork only at training roots. All action heads
are scored on the same two E1264 suffixes and the E1267 held registrations.
"""
from argparse import ArgumentParser
from io import BytesIO
import json
from pathlib import Path
from types import SimpleNamespace

import numpy as np

from checkpoint_window import regular, require
import delayed_state
import fork_noise
import fork_race as race
import opening_pairs_score as original
import plan_actions as visible
from plan_actions_score import Paired
import plan_budget
import plan_repeat as repeat
import plan_repeat_report as history
from span_window import _bind


def values(roots, wins):
    """Return both arms, including actual outcomes after the final horizon."""
    expected = plan_budget.targets(roots, wins)
    result = np.repeat(wins.astype(float)[:, :, None], 3, axis=2)
    for i, root in enumerate(roots):
        if root:
            for arm, future in enumerate(root['future']):
                result[i, arm, :len(future)] = (np.asarray(future)+1.)/2
    require(np.array_equal(result[:, 0]-result[:, 1], expected), 'Changed value clock')
    return result


def agreement(events):
    """Count same kind, jointly observed, and union by post-root main ordinal."""
    rows = []
    for window in (0, 1):
        left, right = [{(i, j): kind for i, a, d, j, _, kind in events if a == arm and d == window}
                       for arm in (0, 1)]
        both = left.keys() & right.keys()
        rows.append([sum(left[k] == right[k] for k in both), len(both), len(left.keys() | right.keys())])
    return np.asarray(rows, dtype=np.int64)


def sources(folder, slot, pins):
    archived = delayed_state.sources(folder, slot)
    path, seed, roots, arms, first = next(archived)
    yield path, seed, roots, arms, first
    yield from archived
    evidence = _bind(history.evidence, repeat=SimpleNamespace(
        LABEL=race.LABEL, __file__=race.__file__, OUTPUTS=repeat.OUTPUTS))
    for draw, pin in enumerate(pins, start=1):
        where = race.directory(folder, slot, draw)
        files = evidence(where, slot, draw, pin)
        require(regular(path).read_bytes() == regular(where/'work.json').read_bytes(), 'Changed work')
        new, later = repeat.audited(where, visible.N, roots, arms)
        with np.load(BytesIO(visible.checked(where/'observed.npz', files['observed.npz'])),
                     allow_pickle=False) as z:
            data = {k: z[k] for k in z}
        visible.validate(data, new)
        require(all(np.array_equal(data[k], first[k]) for k in
                    ('active', 'state', 'actions', 'kinds', 'before')), 'Changed root across draws')
        yield path, seed, new, later, data


def load(folder, pins):
    rows, scores, counts, steps = [], [], [], []
    for slot in range(4):
        sample = original.sample(folder, slot, visible.PINS[slot])
        rows.extend(sample)
        slot_scores, slot_counts, slot_steps = [], [], []
        for _, _, roots, arms, data in sources(folder, slot, pins[slot::4]):
            wins = delayed_state.outcomes(arms)
            if not slot_scores:
                require(np.array_equal(wins, [row[2] for row in sample])
                        and np.array_equal(data['active'], [row[3] for row in sample]),
                        'Unmatched collector features')
            slot_scores.append(values(roots, wins))
            slot_counts.append(agreement(data['events'].tolist()))
            slot_steps.append([sum(e['steps'] for e in a['ends']) for a in arms])
        scores.append(slot_scores)
        counts.append(slot_counts)
        steps.append(slot_steps)
    index, slot, _, active, _, _, x, _ = map(np.asarray, zip(*rows, strict=True))
    require(np.array_equal(index, np.tile(np.arange(430), 4))
            and np.array_equal(slot, np.repeat(np.arange(4), 430))
            and x.shape == (1720, 192) and np.isfinite(x).all(), 'Different feature panel')
    return index, slot, active, x, np.concatenate(scores, axis=1), np.sum(counts, 0), np.sum(steps, 0)


def predictions(index, active, x, scores):
    held = index % 3 == 0
    fit = plan_budget.split(index).any(0) & active
    require(not (fit & held).any(), 'Training and scoring overlap')
    # Fit each suffix independently with the archived E1238 features.
    train = scores[:, fit, 0] - scores[:, fit, 1]
    return np.stack([original.fit(x[fit], y, x[held]) for y in train])


def transfer(index, slot, active, x, scores):
    held = index % 3 == 0
    pair = Paired(index[held], slot[held])
    eligible = active[held]
    models = predictions(index, active, x, scores)
    a, b = scores[1:3, ..., -1][:, held].transpose(2, 0, 1)
    results = {}
    for j, name in enumerate(original.NAMES):
        p = models[:, :, j]
        choose = eligible & (p < 0)
        delta = choose[:, None] * (b-a)
        loss = ((p[:, None] - (a-b))**2).mean(axis=1)
        gain = delta.mean(axis=1)
        def report(y, mask):
            old, new = y[:3].mean(0), y[3:].mean(0)
            return dict(old=pair.estimate(old, mask), new=pair.estimate(new, mask),
                        difference=pair.estimate(new-old, mask))
        results[name] = dict(switches=choose.sum(1).tolist(), net=delta.sum((1, 2)).astype(int).tolist(),
                             win_points=report(100*gain, np.ones_like(eligible)), mse=report(loss, eligible))
    return dict(train=int((plan_budget.split(index).any(0) & active).sum()),
                active=int(eligible.sum()), games=a.size, favorite=int(a.sum()), heads=results)


def study(folder, pins):
    require(len(pins) in (4, 8) and len(set(pins)) == len(pins), 'Need complete independent draws')
    index, slot, active, x, scores, counts, steps = load(folder, pins)
    require(not (scores[:, ~active, 0] - scores[:, ~active, 1]).any(), 'Unmatched unforked games')
    return dict(pins=pins, active=int(active.sum()), steps=steps.tolist(), agreement=counts.tolist(),
                noise={k: fork_noise.compare(index, scores[:3, :, :, j], scores[3:, :, :, j])
                       for j, k in enumerate(original.NAMES)},
                transfer=transfer(index, slot, active, x, scores))


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('pins', nargs='+')
    print(json.dumps(study(Path('.neural').resolve(), parser.parse_args().pins),
                     sort_keys=True, allow_nan=False))
