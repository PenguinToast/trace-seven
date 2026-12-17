"""Break down completed scale panels by seat and path to victory.

All path rates use the full matchup denominator. A loss to agenda points
and a win on agenda points have different winners, even against Hard.
Optional self-play run counts refer only to the first eligible action of
each recorded turn. Neither dataset identifies the chosen server.
"""
import argparse
from collections import Counter
from dataclasses import replace
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fork_curve import panel, read
from scorecard import FINAL, SIDES, TRANSFER, paired


PATHS = ('corp/points', 'corp/flatline', 'runner/points', 'runner/exhaustion',
         'corp/superdeep_borehole', 'runner/jeitinho', 'step_cap')


def breakdown(rows, deals):
    paths = [{} for _ in deals]
    for row in rows:
        outcome = row['outcome']
        pilots = row['corp'], row['runner']
        if pilots in deals[row['index']].capped:
            path = 'step_cap'
        else:
            path = f"{outcome['winner']}/{outcome['reason']}"
        if path not in PATHS:
            raise ValueError(f'Unexpected game ending {path}')
        paths[row['index']][pilots] = path
    result = {}
    for side in SIDES:
        other = 'runner' if side == 'corp' else 'corp'
        # Reuse scorecard's family weights and paired intervals for each
        # binary event. Multiple opponents on a deal share one cluster.
        events = {path: [replace(d, winners={k: side if v == path else other for k, v in p.items()})
                         for d, p in zip(deals, paths, strict=True)] for path in PATHS}
        groups = result[side] = {}
        for name in ('transfer', *FINAL):
            rivals = TRANSFER if name == 'transfer' else (name,)
            stats = paired(deals, side, rivals)
            lost, gained = Counter(), Counter()
            for deal, p in zip(deals, paths, strict=True):
                for rival in rivals:
                    net, control = [(pilot, rival) if side == 'corp' else (rival, pilot)
                                    for pilot in ('net', 'hard')]
                    if (deal.winners[net] == side) != (deal.winners[control] == side):
                        (gained if deal.winners[net] == side else lost)[p[net]] += 1
            by_path = {}
            for path, indicator in events.items():
                item = paired(indicator, side, rivals)
                interval = item['paired95']
                by_path[path] = dict(candidate=item['wins'], hard=item['hard_wins'], delta=item['delta'],
                                     paired95=interval if interval and interval[0] != interval[1] else None)
            groups[name] = dict(games=stats['games'], wins=stats['wins'], hard_wins=stats['hard_wins'],
                                paths=by_path, lost_while_hard_won=dict(lost), won_while_hard_lost=dict(gained))
    return result


def run_choices(path, checkpoint):
    """Descriptive self-play counts, with the hidden assignment ignored."""
    info = read(Path(str(path) + '.manifest.json'))
    checksum = hashlib.sha256()
    all_games, selected = set(), set()
    counts = {k: Counter(observations=0, runs=0) for k in ('all', 'no_unknown_remote', 'unadvanced', 'advanced')}
    with path.open('rb') as source:
        for n, line in enumerate(source, 1):
            checksum.update(line)
            row = json.loads(line)
            all_games.add(row['game'])
            if row['state'][0] != 1:
                continue
            turn = row['game'], row['state'][2]
            if turn in selected:
                raise ValueError('Expected only the first eligible Runner decision per turn')
            selected.add(turn)
            remote = [s for s in row['slots'] if s[0] == 2 and s[8]]
            group = 'no_unknown_remote' if not remote else 'advanced' if any(s[6] for s in remote) else 'unadvanced'
            for key in ('all', group):
                counts[key]['observations'] += 1
                counts[key]['runs'] += int(row['decision'] == 'run')
    if (info['checkpoint'] != checkpoint or info['version'] != 2 or info['digest'] != checksum.hexdigest()
            or not selected or n != info['observations'] or info['inconsistent']
            or all_games != {f"{info['seed']}/{i}" for i in range(info['games'])}):
        raise ValueError('Missing or mismatched self-play records for this checkpoint')
    return counts


def study(root, at, lane=None, worlds=None):
    fixed = read(root / 'experiment.json')['fixed']
    result = dict(games=at, deals=fixed['evaluation'], lanes={})
    reference = None
    selected = lane or fixed.get('lane')
    for name in (selected,) if selected else ('scratch', 'imitation'):
        if at == fixed.get('anchor', {}).get('games'):
            checkpoint = fixed['anchor']['models'][name]
        else:
            record = read(root / f'{name}-{at:06d}.json')
            if (record['lane'], record['end']) != (name, at):
                raise ValueError('Mislabeled checkpoint')
            checkpoint = record['sha256']
        _, rows, field, deals = panel(root, fixed, name, at, checkpoint)
        if reference is not None and field != reference:
            raise ValueError('Different settings, controls or deal lineups')
        reference = field
        entry = result['lanes'][name] = dict(checkpoint=checkpoint, seats=breakdown(rows, deals))
        if worlds:
            entry['self_play'] = run_choices(worlds / f'{name}-validation.jsonl', checkpoint)
    return result


def display(report):
    print(f"{report['games']:,} training games. Each pair shows candidate/Hard in the same seat.")
    print('Swings count candidate non-wins when Hard won, then candidate wins when Hard lost.')
    for lane, item in report['lanes'].items():
        print(lane)
        print('Seat    Opponent     N      Wins  Corp pts  Flatline Runner pts  R&D empty   Swings')
        for side, groups in item['seats'].items():
            for group, row in groups.items():
                wins = f"{row['wins']}/{row['hard_wins']}"
                paths = [f"{p['candidate']}/{p['hard']}" for p in row['paths'].values()]
                lost, gained = (sum(row[k].values()) for k in ('lost_while_hard_won', 'won_while_hard_lost'))
                print(f"{side:7} {group:8} {row['games']:5} {wins:>9} " +
                      ' '.join(f'{p:>9}' for p in paths[:4]) + f' {lost:4}/{gained}')
                for path, count in zip(PATHS[4:], paths[4:]):
                    if count != '0/0':
                        print('  ', path, count)
        if 'self_play' in item:
            print('Self-play first eligible Runner choices, runs anywhere')
            for key, stats in item['self_play'].items():
                print(f"  {key:20} {stats['runs']}/{stats['observations']}")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--at', type=int, required=True)
    parser.add_argument('--lane', choices=('scratch', 'imitation'))
    parser.add_argument('--worlds', type=Path, help='self-play validation directory for the same frozen checkpoint')
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    try:
        result = study(args.directory, args.at, args.lane, args.worlds)
    except (KeyError, OSError, ValueError, TypeError) as exc:
        parser.error(str(exc))
    if args.json:
        print(json.dumps(result, allow_nan=False))
    else:
        display(result)
