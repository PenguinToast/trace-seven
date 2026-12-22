"""E1077. Estimate sustained Scratch progress across four continuous courses.

Run course_trend.py E1027_END_SHA on the CPU operator with the pinned Bun.
Read the development grids only. Recover retired scoring copies into a
temporary directory per course. Add --relay-scores-only after E859 archive
retirement to use the pinned development records for that course only.
Use --scores-only to verify all four courses from the signed-off scores
and raw outcomes after additional retirements. No rollouts or confirmation access.
"""
import argparse
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cache_strength import (FIELDS, FINAL, LANES, MID, PREVIOUS, ROUNDS, SIDES,
                            align, interval, panels, require, resample)
from credit_deficits import RELAY, STRIDE
from scored_history import archived, relay_scores, scores_only as historical_scores


def collect(end, *, relay_scores_only=False, scores_only=False):
    course = [(panels.study(**{k: True}), pin)
              for k, pin in zip(('relay', 'stride', 'credit', 'cache'),
                                (RELAY, STRIDE, PREVIOUS, end), strict=True)]
    return assemble(course, relay_scores_only=relay_scores_only, scores_only=scores_only)


def assemble(course, *, relay_scores_only=False, scores_only=False):
    """Bind consecutive scores to all four trajectories and check every handoff."""
    ref = keys = prior = None
    seen, controls, hours = set(), set(), []
    series = {s: [] for s in SIDES}
    for field, pin in course:
        if scores_only:
            proof, rows = historical_scores(field, pin)
        elif relay_scores_only and field.receipt == 'relay.verified.json':
            proof, rows = relay_scores(pin)
        else:
            proof, rows = archived(field, pin)
        indices, scores = align(rows, [0, MID, ROUNDS])
        current = (proof['reference'], proof['linux_reference'], field.plan.PAST_SHA)
        require((keys is None or (indices == keys and ref == current))
                and list(rows) == list(field.rule.SEEDS), 'Different grid, rivals or scorer')
        keys, ref = indices, current
        cache = {h for g in proof['controls'].values() for h in g.values()}
        require(len(cache) == 8 and cache.isdisjoint(controls), 'Development controls repeated')
        controls.update(cache)
        points = [(job, slot, lane) for job in rows for slot, lane in enumerate(LANES)]
        require([field.rule.rate(job, slot) for job, slot, _ in points] == [3e-6, 6e-6, 6e-6, 3e-6],
                'Changed rate or lane order')
        for age in (0, MID, ROUNDS):
            sha = tuple(rows[j][lane, age]['sha'] for j, _, lane in points)
            if age == 0 and prior is not None:
                require(sha == prior, 'Disconnected policy history')
            else:
                require(len(set(sha)) == 4 and seen.isdisjoint(sha), 'Repeated policy')
                seen.update(sha)
            prior = sha
        hours.append(proof['mean_gpu_hours_per_learner'])
        for seat in SIDES:
            series[seat].append(scores[seat])
    return keys, hours, {s: np.stack(a) for s, a in series.items()}


def slope(ages):
    """OLS weights for a change over the entire observed span."""
    x = np.asarray(ages, dtype=float)
    require(x.ndim == 1 and np.isfinite(x).all() and x[-1] > x[0]
            and (np.diff(x) >= 0).all(), 'Invalid training ages')
    centered = x-x.mean()
    return centered*(x[-1]-x[0])/(centered@centered)


def trend(table, draws):
    """[course, learner, age, cell, actor, opponent] on the same registered pairs.

    Each handoff has two separate scores at the same policy age. Keep both.
    Resample complete registration pairs across all twelve panels jointly.
    """
    require(table.ndim == 6 and table.shape[:3] == (4, 4, 3) and table.shape[4:] == (2, 4)
            and np.isin(table, [0, 1]).all(), 'Incomplete score table')
    net = table[..., 0, :].astype(float)
    control = table[..., 1, :]
    require((control == control[:, :, :1]).all() and
            (control[:, ::2] == control[:, 1::2]).all(), 'Control mismatch')
    weights = slope([2*i+t for i in range(4) for t in range(3)])
    cells, family = draws

    def stats(x):
        return dict(cell=interval(x.mean(), cells@x), family=interval(x.mean(), family@x))

    result = {}
    for name, indices in FIELDS.items():
        panel = 100*net[..., list(indices)].mean(-1)
        # Average siblings only after computing each trajectory.
        y = panel.transpose(0, 2, 1, 3).reshape(12, 4, -1)
        changes = np.einsum('i,ijk->jk', weights, y)
        faster = changes[[1, 2]].mean(0)
        slower = changes[[0, 3]].mean(0)
        delta = panel[:, :, -1]-panel[:, :, 0]
        redraw = panel[1:, :, 0]-panel[:-1, :, -1]
        direct = y[-1]-y[0]
        require(np.allclose(delta.sum(0)+redraw.sum(0), direct), 'Broken trajectory')
        result[name] = dict(
            fitted_pp=stats(changes.mean(0)), endpoint_pp=stats(direct.mean(0)),
            by_learner_pp=changes.mean(-1).tolist(), faster_minus_slower_pp=stats(faster-slower),
            paired_pp=stats(delta.sum(0).mean(0)), redraw_pp=redraw.mean((1, 2)).tolist(),
            by_course_pp=delta.mean((1, 2)).tolist(), means=y.mean((1, 2)).tolist(),
            second_minus_first_half_pp=stats((delta[2:].sum(0)-delta[:2].sum(0)).mean(0)))
    return result


def report(end, *, relay_scores_only=False, scores_only=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and len(end) == 64
            and all(c in '0123456789abcdef' for c in end), 'Expected CPU and terminal SHA-256')
    keys, hours, data = collect(end, relay_scores_only=relay_scores_only, scores_only=scores_only)
    draws = resample(keys, draws=8000)
    return dict(hours=hours, opponents=FINAL,
                seats={s: trend(table, draws) for s, table in data.items()})


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('end')
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument('--scores-only', action='store_true',
                      help='Check all four published development grids without reading any model files')
    mode.add_argument('--relay-scores-only', action='store_true',
                     help='Recompute E859 from pinned game outcomes without checking E859 model bytes')
    args = cli.parse_args()
    if args.scores_only:
        print('Historical scores only. No physical checkpoints were checked.', file=sys.stderr)
    if args.relay_scores_only:
        print('E859 scores only. Physical E859 checkpoints are outside this analysis.', file=sys.stderr)
    print(json.dumps(report(**vars(args)), allow_nan=False))
