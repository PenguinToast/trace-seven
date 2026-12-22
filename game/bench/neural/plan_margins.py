"""E1516. Does choosing the follow-up jointly change the best opening?

Run plan_margins.py from operator game/ under the E1223 CPU environment.
Both selectors see all four plans on the same four scenarios. Only the
opening score differs (best conditional stream versus average stream).
Forecast one or two rounds. Always play the chosen stream for two rounds.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from plan_screen import tables
import turn_coordination as source


ARMS = ('sample', 'first', 'sequential', 'joint')
HORIZONS = ('one', 'two')
# Scenario bits are world, Corp stream. XOR changes exactly the named bits.
PROBES = ('same', 'other_corp', 'other_world', 'other_both')


def choose(scores):
    """Rank four forecasts. Break ties by original move then stream zero."""
    matrix = scores.reshape(2, 2)
    opening = int(matrix.mean(axis=1).argmax())
    sequential = 2*opening + int(matrix[opening].argmax())
    return sequential, int(scores.argmax())


def select(values):
    """Return execution probabilities and forecast diagnostics, before wins."""
    probs = np.zeros((2, len(ARMS), 4))
    probs[:, 0, :2] = .5
    margins = np.zeros((2, len(PROBES)))
    # One-cell choices are secondary. Integrate the four assignments within
    # each start. Keep this separate from the full-budget comparison.
    single = np.zeros((2, 4))
    changes = np.zeros(2)
    if values is None:
        probs[:] = probs[:, :1]
        return probs, margins, single, changes
    require(values.shape == (2, 4, 4) and (np.abs(values) <= 1).all(), 'Bad forecast table')
    for h, table in enumerate(values):
        seq, joint = choose(table.mean(axis=1))
        probs[h, 1].reshape(2, 2)[seq//2] = .5
        probs[h, 2, seq] = probs[h, 3, joint] = 1
        for s in range(4):
            i, j = choose(table[:, s])
            single[h, j] += .25
            single[h, i] -= .25
            changes[h] += .25*(i != j)
            # Convert signed values to win scale before averaging differences.
            for flip in range(4):
                margins[h, flip] += (table[j, s ^ flip] - table[i, s ^ flip])/8
    return probs, margins, single, changes


def collect(folder):
    original = source.report(folder)
    require(sha256(json.dumps(original, sort_keys=True, allow_nan=False).encode()).hexdigest()
            == '8efa6c9da5cd914e85bf8dc26a960092e96eaea95b30e60dd028f21c88afc289',
            'Different input corpus')
    shape = (2, 2, 3, 144)
    wins, caps, probes = [np.full((*shape, 2, 4), np.nan) for _ in range(3)]
    changed, single, single_changed, steps = [np.zeros((*shape, 2)) for _ in range(4)]
    usable = np.zeros(shape, dtype=bool)
    for k, which in enumerate(source.pool.PINS):
        for g, grid in enumerate('ab'):
            for a, b, r, c, low, high in source.archived(folder, grid, which):
                ix = (k, g, source.FOES.index(a['corp']), a['index'])
                require(np.isnan(wins[ix]).all(), 'Duplicate start')
                values, costs = tables((a, b, r, c))
                p, probes[ix], contrast, single_changed[ix] = select(values)
                if values is not None:
                    usable[ix] = True
                    steps[ix] = costs.sum((1, 2))
                changed[ix] = (p[:, 2] != p[:, 3]).any(axis=1)
                moves = a['root']['moves'] if a['root'] else [-1, -1]
                events = [row['actual'][str(m)] for m in moves for row in (low, high)]
                z = np.array([float(e['winner'] == 'runner') for e in events])
                wins[ix] = p @ z
                caps[ix] = p @ np.array([e['winner'] is None for e in events])
                single[ix] = contrast @ z
                ref = source.pool.outcomes(source.pool.choices(a, b, r, c), z.reshape(2, 2))
                require(np.array_equal(wins[ix][1, [0, 1, 3]], [ref[3], ref[1], ref[0]])
                        and wins[ix][0, 3] == ref[4], 'Changed E1223 choices')
    require(np.isfinite(wins).all() and usable.sum() == 1643, 'Incomplete replay')
    return wins, caps, probes, changed, single, single_changed, steps, usable


def panel(data, keys, draws, foes):
    wins, caps, probes, changed, single, single_changed, steps, usable = (
        np.take(x, foes, axis=2) for x in data)
    results, effects, sensitivity = {}, {}, {}

    def add(key, d, cap):
        effects[key] = d.mean((0, 1, 2))
        # Exactly one underlying capped continuation across the whole archive.
        sensitivity[key] = dict(by_shuffle_pp=(100*d.mean((1, 2, 3))).tolist(),
                                by_grid_pp=(100*d.mean((0, 2, 3))).tolist(),
                                cap_range_pp=sorted([float(100*d.mean()), float(100*(d+cap).mean())]))

    diff = wins[..., 3]-wins[..., 2]
    alt = caps[..., 3]-caps[..., 2]
    for h, name in enumerate(HORIZONS):
        w, c, d = wins[..., h, :], caps[..., h, :], diff[..., h]
        results[name] = dict(wins=dict(zip(ARMS, w.sum((0, 1, 2, 3)).tolist(), strict=True)),
                             steps=int(steps[..., h].sum()), changed=int(changed[..., h].sum()),
                             gains=int((d > 0).sum()), losses=int((d < 0).sum()),
                             single_cell_changed=float(single_changed[..., h].sum()))
        for i, j in ((3, 2), (2, 1), (3, 1), (3, 0)):
            add(f'{name}_{ARMS[i]}_vs_{ARMS[j]}', w[..., i]-w[..., j], c[..., i]-c[..., j])
        for f, label in enumerate(PROBES):
            effects[f'{name}_single_{label}'] = probes[..., h, f].mean((0, 1, 2))
        effects[f'{name}_single_actual'] = single[..., h].mean((0, 1, 2))
    add('two_minus_one', diff[..., 1]-diff[..., 0], alt[..., 1]-alt[..., 0])
    estimates = source.pool._summaries(keys, draws, effects)
    for key, entry in estimates.items():
        del entry['leave_one_family_pp']
        entry.update(sensitivity.get(key, {}))
    return dict(games=usable.size, usable=int(usable.sum()), horizons=results, effects=estimates)


def report(folder):
    data = collect(folder)
    keys = source.pool.families()
    draws = source.pool.resample(keys, draws=10000)
    return {name: panel(data, keys, draws, rivals) for name, rivals in source.SCOPES.items()}


if __name__ == '__main__':
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU only')
    print(json.dumps(report(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
