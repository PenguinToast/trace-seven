"""Report frozen development panels with no search, legal draws or learned draws."""
import argparse
from collections import Counter, defaultdict
from itertools import combinations
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import compare_panels
from scorecard import FINAL, SIDES, TRANSFER, load, paired, read_rows


ARMS = ('base', 'legal', 'learned')
COUNTS = ('windows', 'searched', 'changed', 'rejected', 'pairs', 'proposals')


def check_counts(stats, budget):
    if any(type(stats[k]) is not int or stats[k] < 0 for k in COUNTS):
        raise ValueError('Invalid refinement counters')
    n, searched, changed = stats['windows'], stats['searched'], stats['changed']
    count = budget['count']
    if not (changed <= searched <= n <= budget['limit']
            and stats['proposals'] <= n * budget['proposals']
            and searched * count <= stats['pairs']
            and stats['pairs'] + stats['rejected'] <= min(stats['proposals'], n * count)):
        raise ValueError('Inconsistent search budget or counters')
    for field in ('kinds', 'zones'):
        for a, b in stats[field].values():
            if type(a) is not int or type(b) is not int or not 0 <= b <= a <= searched or b > changed:
                raise ValueError(f'Invalid {field} breakdown')
    # Every searched move has one action kind, but it can have several
    # evidence zones, such as an old remote and new ice simultaneously.
    if [sum(pair[i] for pair in stats['kinds'].values()) for i in (0, 1)] != [searched, changed]:
        raise ValueError('Action kinds do not account for all searches')


def compute(outcomes):
    counts = Counter()
    breakdown = {k: defaultdict(Counter) for k in ('kinds', 'zones')}
    for result in outcomes:
        counts['games'] += 1
        counts['steps'] += result['steps']
        if stats := result.get('refinement'):
            counts.update({key: stats[key] for key in COUNTS})
            for field, total in breakdown.items():
                for kind, (n, changed) in stats[field].items():
                    total[kind].update(searched=n, changed=changed)
    result = {k: counts[k] for k in ('games', 'steps', *COUNTS)}
    result.update(steps_per_game=counts['steps']/counts['games'],
                  skipped=counts['windows'] - counts['searched'],
                  search_rate=counts['searched']/counts['windows'] if counts['windows'] else None,
                  change_rate=counts['changed']/counts['searched'] if counts['searched'] else None)
    for field, total in breakdown.items():
        result[field] = {k: dict(v) for k, v in sorted(total.items())}
    return result


def timing(path, outcomes):
    # ControlCache plays any missing controls first, then both challenger seats
    # together. Only the final arena record includes the challenger games.
    if not path.exists():
        return None
    arenas = [r['arena'] for r in read_rows([path]) if 'arena' in r]
    if not arenas:
        return None
    last = arenas[-1]
    seconds = last['seconds']
    if (last['games'] != len(outcomes) or last['steps'] != sum(r['steps'] for r in outcomes)
            or not math.isfinite(seconds) or seconds <= 0):
        raise ValueError(f'Challenger timing does not match games in {path}')
    return seconds


def arm(folder, label):
    report = json.loads((folder / 'report.json').read_text(encoding='utf8'))
    rows = list(read_rows([folder / (o + '.jsonl') for o in FINAL]))
    settings, deals, opponents = load(rows, 0, report['settings']['games'], False)
    if (settings != report['settings'] or settings['pool'] != 'dev' or set(opponents) != set(FINAL)
            or settings['search'] or any(not r.get('control_key') for r in rows)):
        raise ValueError(f'Expected a matched development panel in {folder}')
    budget = settings['refinement']
    actual = 'base' if not budget else 'learned' if budget['generator'] else 'legal'
    if label != actual:
        raise ValueError(f'Expected {label}, found {actual} in {folder}')
    by_pair = defaultdict(list)
    for row in rows:
        if 'net' not in (row['corp'], row['runner']):
            continue
        side, other = SIDES if row['corp'] == 'net' else SIDES[::-1]
        result = row['outcome']
        if type(result['steps']) is not int or result['steps'] <= 0:
            raise ValueError('Invalid step count')
        if budget:
            check_counts(result['refinement'], budget)
        by_pair[side, row[other]].append(result)
    seats = {}
    for side in SIDES:
        seats[side] = {}
        for group in (*FINAL, 'transfer'):
            rivals = TRANSFER if group == 'transfer' else (group,)
            stats = paired(deals, side, rivals)
            totals = compute(r for rival in rivals for r in by_pair[side, rival])
            seats[side][group] = dict(rate=stats['rate'], wins=stats['wins'], **totals)
        seats[side]['all'] = compute(r for rival in FINAL for r in by_pair[side, rival])
    times = {o: timing(folder / (o + '.log'), by_pair['corp', o] + by_pair['runner', o]) for o in FINAL}
    total = compute(r for games in by_pair.values() for r in games)
    seconds = sum(times.values()) if all(times.values()) else None
    total.update(seconds=seconds, seconds_by_opponent=times,
                 games_per_second=total['games']/seconds if seconds else None,
                 steps_per_second=total['steps']/seconds if seconds else None)
    return dict(settings=settings, seats=seats, compute=total)


def search_curve(root):
    lanes, pending = {}, []
    for lane in ('scratch', 'imitation'):
        arms, comparisons = {}, {}
        folder = root / lane
        for label in ARMS:
            if (folder / label / 'report.json').is_file():
                arms[label] = arm(folder / label, label)
            else:
                pending.append(f'{lane}/{label}')
        for before, after in combinations(arms, 2):
            pair = compare_panels(folder / after, folder / before)
            a, b = (arms[name]['compute']['seconds'] for name in (before, after))
            pair['time_ratio'] = b/a if a and b else None
            comparisons[f'{after}-{before}'] = pair
        if arms:
            lanes[lane] = dict(arms=arms, comparisons=comparisons)
    return dict(lanes=lanes, pending=pending)


def display(report):
    def change(row):
        value = f"{100*row['delta']:+.1f}"
        bounds = row['paired95']
        if bounds:
            value += f' [{100*bounds[0]:+.1f}, {100*bounds[1]:+.1f}]'
        return value

    print('Transfer averages Medium, Guarded and Past. Changes in percentage points use paired 95% intervals.')
    print('Arena timing covers challenger games in both seats. Rejections count sampled world pairs.')
    for lane, data in report['lanes'].items():
        print(lane)
        arms = data['arms']
        pairs = {name: {(r['seat'], r['group']): r for r in pair['rows']}
                 for name, pair in data['comparisons'].items()}
        print('Seat   Group     ' + ''.join(f'{a:>9}' for a in arms) + '  ' + ''.join(f'{p:25}' for p in pairs))
        for side in SIDES:
            for group in (*FINAL, 'transfer'):
                rates = ''.join(f"{a['seats'][side][group]['rate']:9.1%}" for a in arms.values())
                changes = ''.join(f'{change(pair[side, group]):25}' for pair in pairs.values())
                print(f'{side:6} {group:9} {rates}  {changes}')
        for name, item in arms.items():
            c = item['compute']
            clock = f"{c['seconds']:.1f}s" if c['seconds'] else 'time unavailable'
            print(f"{name}  {c['games']} games  {c['steps']} steps  {clock}  {c['windows']} windows  "
                  f"{c['searched']} searched  {c['changed']} changed  {c['rejected']} rejected")
            for side in SIDES:
                counts = item['seats'][side]['all']
                for key in ('kinds', 'zones'):
                    if counts[key]:
                        values = ' '.join(f"{k} {v['changed']}/{v['searched']}" for k, v in counts[key].items())
                        print(f'  {side} {key} changed/searched  {values}')
    if report['pending']:
        print('Pending panels', ', '.join(report['pending']))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory', type=Path)
    p.add_argument('--json', action='store_true')
    args = p.parse_args()
    try:
        result = search_curve(args.directory)
        if args.json:
            print(json.dumps(result, allow_nan=False))
        else:
            display(result)
    except (KeyError, ValueError, TypeError, OSError) as exc:
        p.error(str(exc))
