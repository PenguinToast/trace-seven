"""Prepare family-disjoint development and confirmation deals from nrdbTour.ts prepare.
Run prepare PREPARED_DIR OUT, then play JSONL with nrdbTour.ts play.
Name outputs COHORT-XY.jsonl, where X is the Corp pilot and Y the Runner.
A=88e9a942, B=ec47e124, C=candidate. Run report OUT for paired wins CSV.
Optional DB and BD outcomes replay the corresponding CB and BC deals with a
recorded sequence, using candidate D with effect search disabled.
Explicit match errors go to stderr. Drop that seed from every comparison with
the same fixed opponent, including comparisons between the other two pilots.
Missing results or mismatched seats still fail the report.
"""

import argparse
import csv
import hashlib
import json
import math
import sys
from pathlib import Path

CORP = ('next-ice', 'big-ice-oversight', 'current-denial', 'net-damage-ambush', 'agenda-exchange')
RUNNER = ('security-testing', 'prepaid-events', 'blackmail-recursion', 'nexus-link', 'twinning')
FOCUS = {'rp': 'jinteki_replicating_perfection', 'mn': 'nbn_making_news'}
SIDES = ('corp', 'runner')


def rows(path):
    with path.open(encoding='utf8') as stream:
        for row in stream:
            yield json.loads(row)


def digest(s):
    return hashlib.sha256(s.encode()).hexdigest()


def prepare(src, out):
    out.mkdir(parents=True, exist_ok=True)
    meta = {d['id']: d for d in rows(src / 'index.jsonl') if 'key' in d}
    decks = {}
    seen = set()
    old_pairs = set()
    for shard in src.glob('pairs-*.jsonl'):
        for game in rows(shard):
            old_pairs.add((game['corp']['id'], game['runner']['id']))
            for side in SIDES:
                deck = game[side]
                uid = deck['id']
                decks[uid] = deck
                # The paired and additional samples in the December 19 archive
                # used seed prefixes below 0x50. Reserve all of those lists for development.
                if int(game['seed'][5:7], 16) < 0x50:
                    seen.add(uid)
    if set(meta) != set(decks):
        raise ValueError('Incomplete tour shards')
    order = sorted(decks, key=lambda k: digest('sequence-v1-' + meta[k]['key']))
    used = set()

    def take(side, n, predicate, confirm=True):
        found = []
        for k in order:
            if k in used or (confirm and k in seen):
                continue
            d = meta[k]
            if d['side'] != side or not predicate(d):
                continue
            used.add(k)
            found.append(k)
            if len(found) == n:
                return found
        raise ValueError(f'Insufficient {side} lists, found {len(found)} of {n}')

    def game(c, r, cohort, **tags):
        if (c, r) in old_pairs:
            raise ValueError('Repeated tour pairing')
        seed = 'sequence-v1-' + cohort + '-' + digest(c + r)[:20]
        return dict(seed=seed, corp=decks[c], runner=decks[r], **tags)

    def save(name, games):
        file = out / (name + '.jsonl')
        with file.open('w', encoding='utf8', newline='\n') as f:
            for g in sorted(games, key=lambda g: g['seed']):
                print(json.dumps(g, separators=(',', ':'), ensure_ascii=False), file=f)
        print(name, len(games), hashlib.sha256(file.read_bytes()).hexdigest())

    # Balanced whole-package test. A list can satisfy more than one tag.
    # Assign it only once, with priority given to the first matching sample.
    cs = {tag: take('corp', 200, lambda d: tag in d['tags'] and d['identity'] not in FOCUS.values())
          for tag in CORP}
    rs = {tag: take('runner', 200, lambda d: tag in d['tags']) for tag in RUNNER}
    games = []
    for i, c in enumerate(CORP):
        for j, r in enumerate(RUNNER):
            for n in range(40):
                games.append(game(cs[c][40 * j + n], rs[r][40 * i + n], 'families', corpTag=c, runnerTag=r))
    save('families', games)

    reserved = set(CORP + RUNNER)

    def draw(name, identity, n, confirm):
        def allowed(d):
            return confirm or reserved.isdisjoint(d['tags'])

        corps = take('corp', n, lambda d: allowed(d) and (
            d['identity'] == identity if identity else d['identity'] not in FOCUS.values()), confirm)
        # Prefer contemporary opponents without repeating the original tour pairing.
        runners = [k for k in order if k not in used and (not confirm or k not in seen)
                   and decks[k]['side'] == 'runner' and allowed(meta[k])]
        games = []
        for c in corps:
            year = int(decks[c]['date'][:4])
            r = next(k for k in runners if k not in used and (c, k) not in old_pairs
                     and abs(int(decks[k]['date'][:4]) - year) <= 1)
            games.append(game(c, r, name))
            used.add(r)
        save(name, games)

    for name, identity in FOCUS.items():
        draw(name, identity, 400, True)
    for name, identity in FOCUS.items():
        draw('dev-' + name, identity, 200, False)
    draw('dev', None, 800, False)


def paired_interval(n, gained, lost):
    """95% score interval for a difference of paired win proportions.
    For each hypothesized delta d, fit the fraction q of discordant outcomes.
    Their probabilities are (q+d)/2 and (q-d)/2. The remaining 1-q agree.
    Inverting the test avoids a zero-width interval if no outcomes changed.
    """
    observed = (gained - lost) / n
    discordant = (gained + lost) / n

    def bound(outside):
        inside = observed
        for _ in range(60):
            d = (inside + outside) / 2
            b = discordant + observed * d
            c = observed * d - (1 - discordant) * d * d
            q = max(abs(d), (b + math.sqrt(max(0, b * b - 4 * c))) / 2)
            if n * (observed - d)**2 <= 1.96**2 * (q - d * d):
                inside = d
            else:
                outside = d
        return round(100 * inside, 2)

    return round(100 * observed, 2), bound(-1), bound(1)


def report(folder):
    writer = csv.writer(sys.stdout)
    writer.writerow(['cohort', 'side', 'before', 'after', 'package', 'deals', 'excluded', 'winsBefore',
                     'winsAfter', 'gained', 'lost', 'deltaPP', 'lower95PP', 'upper95PP'])
    for cohort in ('families', *FOCUS):
        games = {g['seed']: g for g in rows(folder / (cohort + '.jsonl'))}
        if cohort == 'families':
            comparisons = [('BB', 'CB'), ('BC', 'CC'), ('BB', 'BC'), ('CB', 'CC')]
        else:
            comparisons = [(x + r, y + r) for r in 'AB' for x, y in ('AB', 'AC', 'BC')]
        for control in ('DB', 'BD'):
            if (folder / (cohort + '-' + control + '.jsonl')).exists():
                comparisons.append((control, control.replace('D', 'C')))
        results = {}
        errors = []
        for version in sorted(set(v for pair in comparisons for v in pair)):
            file = folder / (cohort + '-' + version + '.jsonl')
            scores = {}
            for g in rows(file):
                key = g['seed']
                if key in scores:
                    raise ValueError(f'Duplicate game in {file} at {key}')
                if g.get('error'):
                    print(file.name, key, g['error'], file=sys.stderr)
                    errors.append((version, key))
                elif g.get('winner') not in (*SIDES, 'draw'):
                    raise ValueError(f'Missing outcome in {file} at {key}')
                if any(g[side] != games[key][side]['id'] for side in SIDES):
                    raise ValueError(f'Mismatched game in {file} at {key}')
                scores[key] = g
            if 'D' not in version and scores.keys() != games.keys():
                raise ValueError(f'Incomplete {file}')
            results[version] = scores
        for before, after in comparisons:
            side = 'corp' if before[1] == after[1] else 'runner'
            fixed = 1 if side == 'corp' else 0
            missing = {k for v, k in errors if v[fixed] == before[fixed]}
            tags = sorted({g[side + 'Tag'] for g in games.values()}) if cohort == 'families' else []
            groups = {'all': set(games)}
            for tag in tags:
                groups[tag] = {k for k, g in games.items() if g[side + 'Tag'] == tag}
            if 'D' in before:
                triggered = {k for k, g in results[after].items() if not g.get('error')
                             and any(p['side'] == side for p in g['evidence']['paths'])}
                if triggered != results[before].keys():
                    raise ValueError(f'Control {before} differs from the triggered sample')
                groups = {'search-triggered': triggered} if triggered else {}
            for tag, keys in groups.items():
                excluded = len(keys & missing)
                keys -= missing
                if not keys:
                    raise ValueError(f'No complete pairs for {cohort} {before}/{after} {tag}')
                old = {k for k in keys if results[before][k]['winner'] == side}
                new = {k for k in keys if results[after][k]['winner'] == side}
                gains, losses = len(new - old), len(old - new)
                writer.writerow([cohort, side, before, after, tag, len(keys), excluded, len(old), len(new),
                                 gains, losses, *paired_interval(len(keys), gains, losses)])


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest='command', required=True)
    make = sub.add_parser('prepare')
    make.add_argument('src', type=Path)
    make.add_argument('out', type=Path)
    sub.add_parser('report').add_argument('out', type=Path)
    args = p.parse_args()
    if args.command == 'prepare':
        prepare(args.src, args.out)
    else:
        report(args.out)
