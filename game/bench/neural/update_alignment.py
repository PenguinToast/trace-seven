"""Measure the local policy change on the games used for an update and on its sibling's.

Run update_transfer.py for ppo-428-a and ppo-428-b first, then
python -B bench/neural/update_alignment.py .neural/update-e510
For the separate E398 replication, generate curve-a and curve-b, then use --original.
Confidence intervals describe resampled openings at fixed fitted weights.
The local derivative does not account for moving to new states.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from paired_credit import advantage
from response_clock import Game, ORDINARY, RESPONSE, actor, streaks
from update_transfer import FIELDS, ORDERED, SOURCES


TRACES = ('current', 'fixed', 'response', 'outcome')


def contributions(rows, side):
    """Per-choice contributions. Same-seat order and opponent voluntary boundaries are retained."""
    gap, reply = streaks(rows[:, [1, 2]], side)
    active = rows[(rows[:, 1] == side) & (rows[:, 2] > 1)]
    result = active[0, 4]
    require(result in (-1, 1) and np.all(active[:, 4] == result) and np.all(abs(active[:, 5]) <= 1),
            'Invalid recorded values')
    game = Game(active[:, 5], result, np.ones(len(active)), gap, reply)
    current = actor(game, ORDINARY).astype(float)
    np.testing.assert_allclose(current, advantage(game.values, result), atol=1e-7, rtol=1e-6)
    # Both alternatives were calibrated solely on E273 rotation 0 for Runner.
    credits = [current, actor(game, (.865, .865), .847), actor(game, RESPONSE, .847), result-game.values]
    direction = active[:, 7:9]
    terms = np.stack(credits, axis=1)[:, :, None] * direction[:, None, :]
    return active[:, 3], np.column_stack((np.ones(len(active)), active[:, 9:], terms.reshape(len(active), -1)))


def score(rows, side):
    return contributions(rows, side)[1].sum(0)


def split(rows, side, *, probability=False):
    # state[3] encodes the seat-visible phase. Keep credit on the complete
    # chronological history and apply the partition to contributions only.
    phase, values = contributions(rows, side)
    groups = [values.sum(0), values[phase == 2].sum(0), values[phase == 6].sum(0),
              values[(phase != 2) & (phase != 6)].sum(0)]
    if probability:
        # Probability of the recorded move under the parent, not max probability.
        chosen = rows[(rows[:, 1] == side) & (rows[:, 2] > 1), FIELDS.index('prob')]
        require(np.all((chosen >= 0) & (chosen <= 1)), 'Invalid parent probability')
        for code in (2, 6):
            for mask in (chosen <= .95, chosen > .95):
                groups.append(values[(phase == code) & mask].sum(0))
    return np.array(groups)


def blocks(rows):
    require(rows.ndim == 2 and rows.shape[1] == len(FIELDS) and np.isfinite(rows).all(),
            'Invalid E510 fields')
    games, counts = np.unique(rows[:, 0], return_counts=True)
    require(np.array_equal(games, np.arange(430)), 'Expected all ordinary games')
    ordered = rows[rows[:, 0].argsort(kind='stable')]
    return np.array([[split(group, seat, probability=True) for seat in (0, 1)]
                     for group in np.split(ordered, counts.cumsum()[:-1])])


def summarize(records, runner):
    # The two seeds on each device and the two devices have separate rolls.
    # Resample whole games within each fitted lane, preserving both directions.
    rng = np.random.default_rng(510)
    samples = np.zeros((2500, records.shape[-1]))
    for lane in records:
        samples += lane[rng.integers(len(lane), size=(len(samples), len(lane)))].sum(axis=1)
    total = records.sum((0, 1))
    point = total / total[0]
    lanes = records.sum(1)
    lanes /= lanes[:, :1].copy()
    samples /= samples[:, :1].copy()

    def contrast(x):
        at = np.concatenate(([point], lanes, samples))
        q = x(at) * 1000
        return dict(mean=q[0], lanes=q[1:1+len(lanes)].tolist(),
                    paired95=np.quantile(q[1+len(lanes):], [.025, .975]).tolist())

    measures = {}
    for i, name in enumerate(TRACES):
        if not runner and name in ('fixed', 'response'):
            continue
        left = 6+2*i
        measures[name] = dict(same=contrast(lambda v: v[:, left]), other=contrast(lambda v: v[:, left+1]),
                              gap=contrast(lambda v: v[:, left] - v[:, left+1]))
    if runner:
        measures['fixed_minus_current'] = contrast(lambda v: v[:, 9]-v[:, 7])
        measures['response_minus_fixed'] = contrast(lambda v: v[:, 11]-v[:, 9])
    return dict(games=int(np.prod(records.shape[:2])), choices=int(total[0]),
                fisher_cosine=point[3]/np.sqrt(point[1]*point[2]), kl=point[4:6].tolist(),
                per_thousand=measures)


def report(folder, original=False):
    lanes, simulators = [], set()
    jobs = SOURCES['cloud-curve-e398'] if original else ORDERED
    for job, archive in jobs.items():
        with np.load(folder/f'{job}-1.npz', allow_pickle=False) as data:
            require(data['job'].item() == job and data['archive'].item() == archive and data['stride'].item() == 1
                    and tuple(data['fields']) == FIELDS, 'Changed data source')
            simulators.add(data['exe'].item())
            lanes.extend(blocks(data[name]) for name in ('lane0', 'lane1'))
    require(len(simulators) == 1, 'Mixed simulator builds')
    rows = np.stack(lanes)
    report = dict(exe=simulators.pop())
    for i, name in enumerate(('corp', 'runner')):
        report[name] = summarize(rows[:, :, i, 0], bool(i))
        report[name]['exploratory'] = {label: summarize(rows[:, :, i, j], bool(i))
                                       for j, label in enumerate(('action', 'response', 'rest'), 1)}
        report[name]['by_chosen_probability'] = {
            phase: {band: summarize(rows[:, :, i, j+k], bool(i))
                    for k, band in enumerate(('at_most_95', 'above_95'))}
            for phase, j in (('action', 4), ('response', 6))}
    return report


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folder', type=Path)
    p.add_argument('--original', action='store_true', help='Use E398 schedules and updates in place of E428')
    args = p.parse_args()
    print(json.dumps(report(args.folder, args.original), allow_nan=False, indent=2))
