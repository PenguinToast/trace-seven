"""Prepare matched Hard Skirmish deals and report wins by package.

Run prepare TOUR SEQUENCE OUT with outputs of nrdbTour.ts prepare + sample
and nrdbHoldout.py prepare. For report OUT, play OUT/attrition.jsonl with
SEQUENCES=1 and save outputs as OUT/attrition-XY.jsonl. X and Y denote Corp
and Runner versions. B is 21af40c0, C is the candidate.
Run paths OUT for observed sequences and draw outcomes. Either report
excludes a deal from all four lineups if a game returned an error.
Run pressure TOUR SEQUENCE FIRST_OUT OUT to prepare fresh PU and net damage
pairings. This replication uses only BB and BC under the same naming scheme.
"""

import argparse
import csv
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

from nrdbHoldout import SIDES, digest, paired_interval, rows

PU = 'jinteki_potential_unleashed'
DAMAGE = {'net-damage-grinder', 'tag-and-bag', 'net-damage-ambush', 'genetics-prison',
          'measured-response', 'punitive', 'core-damage', 'mushin-traps'}
GROUPS = ('pu', 'net-damage-grinder', 'tag-and-bag', 'fast-advance', 'glacier', 'asset-spam')


def package(d):
    if d['identity'] == PU:
        return 'pu'
    for tag in GROUPS[1:]:
        if tag in d['tags'] and (tag in DAMAGE or DAMAGE.isdisjoint(d['tags'])):
            return tag
    return None


def prepare(tour, sequence, out, first=None):
    out.mkdir(exist_ok=True, parents=True)
    previous = [tour / (name + '.jsonl') for name in ('sample', 'additional')]
    previous += [sequence / (name + '.jsonl') for name in
                 ('families', 'rp', 'mn', 'dev', 'dev-rp', 'dev-mn')]
    excluded = {g[s]['id'] for file in previous for g in rows(file) for s in SIDES}
    if first:
        for name in ('attrition', 'dev-pu', 'dev-other'):
            for g in rows(first / (name + '.jsonl')):
                excluded.add(g['runner']['id'])
                if name != 'attrition' or g['corpTag'] != 'pu':
                    excluded.add(g['corp']['id'])
    meta = {d['id']: d for d in rows(tour / 'index.jsonl') if 'key' in d}
    decks = {}
    old_pairs = set()
    for file in tour.glob('pairs-*.jsonl'):
        for g in rows(file):
            c, r = g['corp'], g['runner']
            old_pairs.add((c['id'], r['id']))
            # The earlier grinder experiment used every legal PU list.
            # Reuse the identity's lists with fresh opponents and shuffles.
            if c['identity'] == PU:
                excluded.add(r['id'])
            for d in (c, r):
                decks[d['id']] = d
    if decks.keys() != meta.keys():
        raise ValueError('Incomplete tour shards')
    prefix = 'pressure-v1-' if first else 'attrition-v1-'
    order = sorted(decks, key=lambda k: digest(prefix + meta[k]['key']))
    corps = [k for k in order if meta[k]['side'] == 'corp']
    runners = [k for k in order if meta[k]['side'] == 'runner' and k not in excluded]
    years = {k: int(d['date'][:4]) for k, d in meta.items()}
    used = set()

    def panel(tag, n, repeat=1, dev=False):
        candidates = [k for k in corps if k not in used and (dev or k not in excluded)
                      and package(meta[k]) == tag]
        if len(candidates) < n:
            raise ValueError(f'Insufficient {tag} decks')
        for c in candidates[:n]:
            used.add(c)
            for _ in range(repeat):
                r = next(k for k in runners if k not in used and (c, k) not in old_pairs
                         and abs(years[c] - years[k]) <= 1)
                used.add(r)
                yield dict(seed=prefix + digest(c + r)[:20],
                           corp=decks[c], runner=decks[r], corpTag=tag)

    def save(name, games):
        file = out / (name + '.jsonl')
        with file.open('w', encoding='utf8', newline='\n') as f:
            for g in sorted(games, key=lambda g: g['seed']):
                print(json.dumps(g, separators=(',', ':'), ensure_ascii=False), file=f)
        print(name, digest(file.read_text(encoding='utf8')))

    confirm = list(panel('pu', 120, 2))
    for group in (GROUPS[1:2] if first else GROUPS[1:]):
        confirm.extend(panel(group, 240))
    if not first:
        save('dev-pu', panel('pu', 40, 3, True))
        save('dev-other', [g for tag in GROUPS[1:] for g in panel(tag, 80, dev=True)])
    # Replace any exact Worlds or classic fixture after the draw. This
    # preserves every other pairing and leaves the development panel fixed.
    fixtures = set()
    for name in ('historicalWorlds.json', 'classicArchetypes.json'):
        for d in json.loads(Path(__file__).with_name(name).read_text(encoding='utf8')).values():
            fixtures.add(digest(json.dumps([d['identity'], d['cards']], sort_keys=True, separators=(',', ':'))))
    replacements = {}
    for g in confirm:
        for side in SIDES:
            uid = g[side]['id']
            if meta[uid]['key'] not in fixtures:
                continue
            if uid not in replacements:
                new = next(k for k in order if k not in used and k not in excluded
                           and meta[k]['key'] not in fixtures and meta[k]['side'] == side
                           and years[k] == years[uid] and (side == 'runner' or package(meta[k]) == g['corpTag']))
                replacements[uid] = new
                used.add(new)
            g[side] = decks[replacements[uid]]
        c, r = g['corp']['id'], g['runner']['id']
        if (c, r) in old_pairs:
            raise ValueError('Repeated tour pairing')
        g['seed'] = prefix + digest(c + r)[:20]
    save('attrition', confirm)


def interval(groups):
    """Paired score bounds widened where the stratified Corp-cluster SE is larger.

    PU lists each face two opponents. Cluster win changes by Corp list within
    each package before summing variances. If no wins change, use one unit
    per Corp list for the score bounds. These are approximate 95% intervals.
    """
    changes = [d for clusters in groups.values() for c in clusters.values() for d in c]
    n = len(changes)
    gained, lost = changes.count(1), changes.count(-1)
    if not (gained or lost):
        n = sum(map(len, groups.values()))
    delta, low, high = paired_interval(n, gained, lost)
    if 'pu' in groups and (gained or lost):
        variance = 0
        for clusters in groups.values():
            m = len(clusters)
            group_mean = sum(map(sum, clusters.values())) / sum(map(len, clusters.values()))
            variance += m / (m - 1) * sum((sum(v) - group_mean * len(v))**2 for v in clusters.values())
        radius = 1.96 * 100 * variance**0.5 / n
        low, high = min(low, delta - radius), max(high, delta + radius)
    return gained, lost, delta, round(low, 2), round(high, 2)


def load(folder):
    games = {g['seed']: g for g in rows(folder / 'attrition.jsonl')}
    results = {}
    missing = set()
    repeat = all(k.startswith('pressure-v1-') for k in games)
    for seats in (('BB', 'BC') if repeat else ('BB', 'BC', 'CB', 'CC')):
        scores = {}
        for g in rows(folder / ('attrition-' + seats + '.jsonl')):
            seed = g['seed']
            if seed in scores or any(g[s] != games[seed][s]['id'] for s in SIDES):
                raise ValueError(f'Duplicate or mismatched {seats} {seed}')
            if g.get('error'):
                print(seats, seed, g['error'], file=sys.stderr)
                missing.add(seed)
            elif g.get('winner') not in (*SIDES, 'draw'):
                raise ValueError(f'Missing {seats} outcome at {seed}')
            scores[seed] = g
        if scores.keys() != games.keys():
            raise ValueError(f'Incomplete {seats} panel')
        results[seats] = scores
    return games, results, missing


def report(folder):
    games, results, missing = load(folder)
    writer = csv.writer(sys.stdout)
    writer.writerow(['package', 'side', 'before', 'after', 'deals', 'excluded', 'winsBefore',
                     'winsAfter', 'gained', 'lost', 'deltaPP', 'lower95PP', 'upper95PP',
                     'flatlinesBefore', 'flatlinesAfter', 'emptyStackBefore', 'emptyStackAfter',
                     'corpPointWinsBefore', 'corpPointWinsAfter', 'emptyStackLossesBefore', 'emptyStackLossesAfter'])
    for tag in ('all', *GROUPS):
        pool = {k for k, g in games.items() if tag == 'all' or g['corpTag'] == tag}
        if not pool:
            continue
        keys = sorted(pool - missing)
        for before, after in [('BB', 'BC'), ('CB', 'CC'), ('BB', 'CB'), ('BC', 'CC')]:
            if before not in results or after not in results:
                continue
            side = 'runner' if before[0] == after[0] else 'corp'
            a, b = results[before], results[after]
            changes = defaultdict(lambda: defaultdict(list))
            for k in keys:
                delta = (b[k]['winner'] == side) - (a[k]['winner'] == side)
                changes[games[k]['corpTag']][a[k]['corp']].append(delta)
            wins = [sum(r[k]['winner'] == side for k in keys) for r in (a, b)]
            flatlines = [sum(r[k]['condition'] == 'flatline' for k in keys) for r in (a, b)]
            empty = [sum(r[k]['stack'] == 0 for k in keys) for r in (a, b)]
            points = [sum(r[k]['winner'] == 'corp' and r[k]['condition'] == 'points' for k in keys) for r in (a, b)]
            depleted = [sum(r[k]['winner'] == 'corp' and r[k]['stack'] == 0 for k in keys) for r in (a, b)]
            writer.writerow([tag, side, before, after, len(keys), len(pool & missing), *wins,
                             *interval(changes), *flatlines, *empty, *points, *depleted])


def paths(folder):
    """A player can choose several sequences en route to a single goal."""
    games, results, missing = load(folder)
    writer = csv.writer(sys.stdout)
    fields = ['paths', 'incomplete', 'expectedHits', 'hits', 'multiCardHits',
              'targetScores', 'alternateOutScores', 'flatlines', 'successfulRuns', 'targetSteals',
              'resetAttempts', 'resets']
    writer.writerow(['seats', 'side', 'kind', 'dealsWithPath', *fields])
    for version, records in results.items():
        counts = defaultdict(Counter)
        seen = defaultdict(set)
        for seed in sorted(games.keys() - missing):
            for p in records[seed]['evidence']['paths']:
                dig = p.get('dig')
                kind = 'known' if not dig else 'multi' if dig.get('sets') else 'single'
                if sum(s.startswith('fetch ') for s in p['path']) >= 2:
                    kind = 'multi-search'
                key = (p['side'], kind)
                seen[key].add(seed)
                stats = counts[key]
                stats['paths'] += 1
                target = p['path'][-1]
                if target.startswith('score '):
                    stats['targetScores'] += target[6:] in p['scores']
                stats['flatlines'] += p['flatline']
                stats['successfulRuns'] += target in p['runs']
                stats['targetSteals'] += any(s.get('from') == target for s in p['steals'])
                if 'reset' in p:
                    stats['resetAttempts'] += 1
                    stats['resets'] += p['reset']
                if not dig:
                    continue
                drawn = dig['drawn']
                if len(drawn) != dig['draws'] or None in drawn:
                    stats['incomplete'] += 1
                    continue
                # Two copies of the same print need two matching draws.
                hand = Counter(drawn)
                complete = [need for need in dig.get('sets', []) if not (Counter(need) - hand)]
                out = set(dig['outs']).intersection(hand).union(*complete)
                stats['multiCardHits'] += bool(complete)
                stats['hits'] += bool(out)
                if target.startswith('score ') and target[6:] not in p['scores']:
                    stats['alternateOutScores'] += bool(out.intersection(p['scores']))
                stats['expectedHits'] += dig['probability']
        for key, stats in sorted(counts.items()):
            writer.writerow([version, *key, len(seen[key]), *(round(stats[f], 3) for f in fields)])


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest='command', required=True)
    for name in ('prepare', 'pressure'):
        make = sub.add_parser(name)
        make.add_argument('tour', type=Path)
        make.add_argument('sequence', type=Path)
        if name == 'pressure':
            make.add_argument('first', type=Path)
        make.add_argument('out', type=Path)
    sub.add_parser('report').add_argument('out', type=Path)
    sub.add_parser('paths').add_argument('out', type=Path)
    args = p.parse_args()
    if args.command in ('prepare', 'pressure'):
        prepare(args.tour, args.sequence, args.out, getattr(args, 'first', None))
    elif args.command == 'report':
        report(args.out)
    else:
        paths(args.out)
