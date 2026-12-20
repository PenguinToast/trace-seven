"""E839. Score only the mixed-start learners on ordinary E638 development games.

From game/ with CUDA hidden and the pinned Bun on PATH, use --check to read
only the archived parents, ordinary learners and controls. After training
use --evaluate, or omit flags to verify and compare existing results.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import exclusive
import anchor_panels as archive
from dual_report import require
import exchange_panels as panels
from runner_panels import compare
from scorecard import FINAL, SIDES, TRANSFER, paired


def hard_reference(rows):
    """Replace the learner by Hard in the same seat against each rival."""
    grids = dict(rows, combined=rows['a'] + rows['b'])
    rivals = {**{k: (k,) for k in FINAL}, 'transfer': TRANSFER}
    return {key: {seat: {k: paired(deals, seat, field) for k, field in rivals.items()}
                  for seat in SIDES} for key, deals in grids.items()}


def candidate(fit, learners, previous):
    require(set(learners) == {'a', 'b'}, 'Expected both E839 learners')
    point = panels.Endpoint(fit, 23, learners)
    seen = {sha for stage in previous.values() for sha in stage.values()} | {panels.PAST_SHA}
    for arm in 'ab':
        sha = point.fingerprint(arm)
        require(sha not in seen and panels.training.digest(point.checkpoint(arm)) == sha,
                'Changed or repeated mixed endpoint')
        seen.add(sha)
    return point


def report(*, check=False, play=False):
    require(not (check and play), 'Choose preflight or evaluation')
    points, rates, fields = archive.setup(anchor=False, launch=check or play)
    rows, times = {}, {}
    for name, point in points.items():
        rows[name], times[name] = archive.read(point, fields)
    result = dict(checkpoints={k: p.hashes for k, p in points.items()}, panel_s=times,
                  games_h=rates, grids={a: f['deals'] for a, f in fields.items()},
                  parent_to_control=compare(rows, 'parent', 'control'),
                  note='E638 development only. Paired intervals cluster rivals by opening and '
                       'condition on these fitted policies. Step caps count as nonwins.')
    if check:
        return result

    # Training verifies both complete histories before any new panel can start.
    import natural_results
    from natural_stream import ROOT
    run = natural_results.report()
    mixed = candidate(ROOT/'fit', run['learners'], result['checkpoints'])
    if play:
        with exclusive(ROOT/'panels.lock'):
            panels.evaluate(mixed, grid=archive.Grid)
    rows['mixed'], times['mixed'] = archive.read(mixed, fields)
    result['checkpoints']['mixed'] = {arm: mixed.fingerprint(arm) for arm in 'ab'}
    if 'games_h' in run:
        rates['mixed'] = run['games_h']
    return dict(result, control_to_mixed=compare(rows, 'control', 'mixed'),
                parent_to_mixed=compare(rows, 'parent', 'mixed'),
                mixed_vs_hard_control=hard_reference(rows['mixed']))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group()
    action.add_argument('--check', action='store_true')
    action.add_argument('--evaluate', action='store_true')
    args = parser.parse_args()
    print(json.dumps(report(check=args.check, play=args.evaluate), allow_nan=False))
