"""Compare two development checkpoints, or completed matched forks at the same budget.

Counts use all games. Rate changes weight family pairs equally and cluster by
deal, including the two opponents in the Medium + Guarded column.
"""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import difference
from fork_curve import compare, panel, read
from outcomes import PATHS
from scorecard import SIDES, paired


GROUPS = {'medium+guarded': ('medium', 'guarded'), 'past': ('past',), 'hard': ('hard',)}


def snapshot(root, fixed, lane, end):
    name = f'{lane}-{end:06d}'
    if end == fixed.get('anchor', {}).get('games'):
        checkpoint = fixed['anchor']['models'][lane]
    elif not end:
        report = read(root / (name + '-dev.json'))['report']
        checkpoint = fixed['imitation'] if lane == 'imitation' else read(root / report / 'plan.json')['checkpoint']
    else:
        record = read(root / (name + '.json'))
        if (record['lane'], record['end']) != (lane, end):
            raise ValueError(f'Mislabeled checkpoint for {name}')
        checkpoint = record['sha256']
    _, rows, field, deals = panel(root, fixed, lane, end, checkpoint)
    return checkpoint, field, deals, ending_paths(rows, deals)


def ending_paths(rows, deals):
    endings = [{} for _ in deals]
    for row in rows:
        i, pilots = row['index'], (row['corp'], row['runner'])
        outcome = row['outcome']
        path = ('step_cap' if pilots in deals[i].capped
                else f"{outcome['winner']}/{outcome['reason']}")
        if path not in PATHS:
            raise ValueError(f'Unexpected ending {path}')
        endings[i][pilots] = path
    return endings


def events(deals, endings, seat, path):
    # A flatline is a Corp win but also a Runner loss. Count the occurrence
    # of each ending independently of the seat under evaluation.
    return [replace(d, winners={k: seat if v == path else None for k, v in p.items()})
            for d, p in zip(deals, endings, strict=True)]


def changes(old, new, seat, opponents):
    return dict(before=paired(old, seat, opponents)['wins'], after=paired(new, seat, opponents)['wins'],
                **difference(new, old, seat, opponents))


def study(root, fork=None, *, start=None, at=None, lane=None):
    plan = read(root / 'experiment.json')
    fixed = plan['fixed']
    if at is None:
        at = max(s['end'] for s in plan['steps'] if s['evaluate'])
    if fork is not None:
        if start is not None:
            raise ValueError('Compare forks at the same budget, without --start')
        # Authenticate schedules, initial games and treatment before comparing endpoints.
        lanes = compare(root, fork, lane)['lanes']
        other = read(fork / 'experiment.json')['fixed']
        start = at
    else:
        start = fixed.get('anchor', {}).get('games', 0) if start is None else start
        if not 0 <= start < at:
            raise ValueError('Select two increasing checkpoint budgets')
        selected = lane or fixed.get('lane')
        lanes = (selected,) if selected else ('scratch', 'imitation')
        fork, other = root, fixed

    result = dict(start=start, at=at, deals=fixed['evaluation'], lanes={})
    reference = None
    for learner in lanes:
        before, field, old, first = snapshot(root, fixed, learner, start)
        after, check, new, last = snapshot(fork, other, learner, at)
        if field != check or (reference is not None and field != reference):
            raise ValueError('Different development settings, controls or deal lineups')
        reference = field
        rows = []
        result['lanes'][learner] = dict(before=before, after=after, rows=rows)
        for seat in SIDES:
            indicators = {p: (events(old, first, seat, p), events(new, last, seat, p)) for p in PATHS}
            for group, rivals in GROUPS.items():
                paths = {p: changes(a, b, seat, rivals) for p, (a, b) in indicators.items()}
                rows.append(dict(seat=seat, group=group, games=len(old)*len(rivals), paths=paths,
                                 **changes(old, new, seat, rivals)))
    return result


def display(result):
    print(f"{result['start']:,} vs {result['at']:,} games per lane, {result['deals']} matched deals.")
    print('Win change in percentage points with paired 95% intervals. Ending changes are counts.')
    for lane, trial in result['lanes'].items():
        print(lane)
        print('Seat    Opponents         N Before After  Change [95%]           Corp pts Flatline Run pts C other R other Caps')
        for r in trial['rows']:
            bounds = r['paired95']
            ci = f'[{100*bounds[0]:+.1f},{100*bounds[1]:+.1f}]' if bounds else 'n/a'
            delta = {p: v['after'] - v['before'] for p, v in r['paths'].items()}
            caps = r['paths']['step_cap']
            print(f"{r['seat']:7} {r['group']:14} {r['games']:4} {r['before']:6} {r['after']:5} "
                  f"{100*r['delta']:+6.1f} {ci:18} {delta['corp/points']:+7} {delta['corp/flatline']:+8} "
                  f"{delta['runner/points']:+7} {delta['corp/superdeep_borehole']:+7} "
                  f"{delta['runner/exhaustion']+delta['runner/jeitinho']:+7} {caps['before']}/{caps['after']}")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('fork', nargs='?', type=Path)
    parser.add_argument('--start', type=int, help='earlier checkpoint in the same run (default anchor)')
    parser.add_argument('--at', type=int, help='checkpoint budget (default planned final)')
    parser.add_argument('--lane', choices=['scratch', 'imitation'])
    parser.add_argument('--json', action='store_true', help='include counts and paired intervals for each ending')
    args = parser.parse_args()
    try:
        report = study(args.root, args.fork, start=args.start, at=args.at, lane=args.lane)
    except (ValueError, KeyError, TypeError, OSError) as exc:
        parser.error(str(exc))
    if args.json:
        print(json.dumps(report, allow_nan=False))
    else:
        display(report)
