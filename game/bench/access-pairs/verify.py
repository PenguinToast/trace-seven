"""Read the paired access study or replay pairs with the two pilot directories."""
import argparse
from collections import Counter
import csv
import gzip
import hashlib
import json
import math
from pathlib import Path
import random
import subprocess
import sys
from tempfile import TemporaryDirectory

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent))
from nrdbHoldout import paired_interval


def count(game):
    summary, choices, runs, steals = (game[k] for k in ('summary', 'decisions', 'runs', 'steals'))
    jacks = [r for r in runs if r['kind'] == 'jack']
    decisions = {int(x['key'].split('.')[0]): x for x in choices}
    planned = [(r, decisions[r['finish']].get('itinerary'))
               for r in jacks if r['finish'] in decisions]
    planned = [(r, plan) for r, plan in planned if plan and plan['visits'] > 1]
    def reached(r, plan):
        return any(s['turn'] == r['turn'] and s['decision'] > r['finish'] and
                   s['kind'] == 'success' and s['server'] in plan['goals'] for s in runs)
    def stole_later(r):
        return any(s['turn'] == r['turn'] and s['decision'] > r['finish'] for s in steals)
    later_runs = {s['decision'] for r, s in zip(runs, runs[1:]) if r['turn'] == s['turn']}
    sites = Counter(x.get('site') for x in steals)
    # A look and a steal can show the same title on different copies.
    peeks = [e for e in game['looks'] if e.get('agenda')]
    follow = sum(any(s['turn'] == p['turn'] and s['decision'] >= p['decision'] and
                     s.get('site') == 'rd' and s['id'] == p['ids'][0] for s in steals) for p in peeks)
    trace = [[d['key'] for d in choices], runs, steals, game['accesses'], game['looks']]
    return dict(
        win='' if summary['winner'] is None else int(summary['winner'] == 'runner'),
        flatline=int(summary['condition'] == 'flatline'),
        turns=summary['turns'], points=summary['runnerPoints'], decisions=len(choices),
        cpuUs=sum(d['cpu'] for d in choices), runs=len(runs),
        successful=sum(r['kind'] == 'success' for r in runs),
        accesses=len(game['accesses']), steals=len(steals), hq=sites['hq'], rd=sites['rd'],
        archives=sites['archives'], remote=sum(n for k, n in sites.items() if k and k.startswith('remote')),
        laterSteals=sum(s.get('run') in later_runs for s in steals),
        jack=len(jacks), jackAtRoot=sum(r['iceAhead'] == 0 for r in jacks),
        jackThenSteal=sum(map(stole_later, jacks)), plannedJack=len(planned),
        goalAfterJack=sum(reached(r, plan) for r, plan in planned),
        agendaLooks=len(peeks), laterMatchingRd=follow,
        trace=hashlib.sha256(json.dumps(trace, sort_keys=True).encode()).hexdigest(),
    )


def pair(before, after):
    assert after['seed'] == before['seed']
    rows = [count(x) for x in (before, after)]
    for x, y in zip(before['decisions'], after['decisions']):
        if x['key'] != y['key']:
            assert x['turn'] == y['turn'] and x['phase'] == y['phase']
            for row, d, match in zip(rows, (x, y), (before, after)):
                move = d.get('movement', {})
                n = int(d['key'].split('.')[0])
                steals = sum(s['turn'] == d['turn'] and s['decision'] >= n for s in match['steals'])
                row.update(firstKey=d['key'], firstKind=d['kind'], firstPhase=d['phase'],
                           firstServer=move.get('server', ''), firstIce=move.get('iceAhead', ''),
                           firstTurnSteals=steals)
            break
    else:
        assert rows[0]['trace'] == rows[1]['trace']
        for row in rows:
            row.update(firstKey='', firstKind='', firstPhase='', firstServer='', firstIce='', firstTurnSteals='')
    return rows


def crossed_interval(deals, changes):
    # Resample Corp and Runner deck IDs independently and multiply their
    # frequencies. Keep the before/after results of each match together.
    rng = random.Random(342)
    c, r = [[deals[k][s]['id'] for k in changes] for s in ('corp', 'runner')]
    corps, runners = sorted(set(c)), sorted(set(r))
    samples = []
    for _ in range(5000):
        left = Counter(rng.choices(corps, k=len(corps)))
        right = Counter(rng.choices(runners, k=len(runners)))
        weights = [left[a] * right[b] for a, b in zip(c, r)]
        samples.append(100 * sum(w * d for w, d in zip(weights, changes.values())) / sum(weights))
    samples.sort()
    return samples[125], samples[4874]


def report(deals, rows):
    selected = {p: [k for k, d in deals.items() if d['panel'] == p]
                for p in sorted(set(d['panel'] for d in deals.values()))}
    selected['adam-all'] = [k for k, d in deals.items() if 'adam' in d['runner']['identity']]
    selected['other-reboot'] = sorted(set(selected['reboot']) - set(selected['adam-all']))
    for group in ('glacier', 'rush', 'other'):
        selected[group] = [k for k in selected['nrdb'] if deals[k]['corpTag'].split('-')[0] == group]
    for group in ('preset', 'bonus'):
        selected[group] = [k for k in selected['reboot'] if deals[k]['corpTag'] == group]
    intervals, rates = {}, {}
    for panel, all_keys in selected.items():
        keys = [k for k in all_keys if all(r['win'] != '' for r in rows[k])]
        if len(keys) < len(all_keys):
            print(panel, 'excludes unfinished pairs', sorted(set(all_keys) - set(keys)))
        old, new = [{k for k in keys if rows[k][i]['win'] == '1'} for i in (0, 1)]
        gained, lost = len(new - old), len(old - new)
        delta, lo, hi = paired_interval(len(keys), gained, lost)
        if panel == 'cross':
            lo, hi = crossed_interval(deals, {k: int(k in new) - int(k in old) for k in keys})
        rates[panel] = [100 * len(wins) / len(keys) for wins in (old, new)]
        intervals[panel] = (100 * (gained - lost) / len(keys), lo, hi)
        print(f'{panel} {len(old)} → {len(new)} wins in {len(keys)} pairs, '
              f'{gained} gained, {lost} lost, {delta:+.2f} pp [{lo:+.2f}, {hi:+.2f}]')
    # Recover variances from the score bounds for independent strata.
    a, b = intervals['nrdb'], intervals['reboot']
    x, y = 960 / 1830, 870 / 1830
    delta = x * a[0] + y * b[0]
    lo, hi = [math.hypot(x * (a[i] - a[0]), y * (b[i] - b[0])) for i in (1, 2)]
    before, after = [x * n + y * r for n, r in zip(rates['nrdb'], rates['reboot'])]
    print(f'Weighted primary {before:.2f}% → {after:.2f}%, '
          f'{delta:+.2f} pp [{delta-lo:+.2f}, {delta+hi:+.2f}]')


def replay(deals, rows, base, after, seed, before=None):
    keys = [seed] if seed else list(deals)
    with TemporaryDirectory() as tmp:
        manifest = Path(tmp) / 'deals.jsonl'
        for i in range(0, len(keys), 40):
            group = keys[i:i + 40]
            manifest.write_text(''.join(json.dumps(deals[k]) + '\n' for k in group))
            arms = []
            for pilot in (before or base, after):
                out = subprocess.check_output([here.parents[1] / 'with-bun', 'bun', '--smol',
                        here / 'play.mjs', base, pilot, manifest], text=True)
                arm = list(map(json.loads, out.splitlines()))
                assert [g['seed'] for g in arm] == group
                arms.append(arm)
            for k, a, b in zip(group, *arms):
                for actual, expected in zip(pair(a, b), rows[k]):
                    for field, val in actual.items():
                        if field != 'cpuUs':
                            assert str(val) == expected[field], (k, field, val, expected[field])
    print(f'Verified {len(keys)} replayed pairs')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--study', choices=['pairs', 'exits', 'intermediate'], default='pairs',
                        help='the original panel, confirmation, or confirmation comparing against 6bf3ee631')
    parser.add_argument('--base', type=Path, help='game directory at 970b84768')
    parser.add_argument('--after', type=Path, help='updated game directory')
    parser.add_argument('--before', type=Path, help='game directory at 6bf3ee631 for intermediate replays')
    parser.add_argument('--seed', help='one shuffle to replay')
    args = parser.parse_args()
    path = here if args.study == 'pairs' else here.parent / 'access-exits'
    sizes = dict(nrdb=343, reboot=870)
    if args.study == 'pairs':
        sizes.update(cross=617, adam=506)
    elif args.study == 'exits':
        sizes.update(oldr=300, new=100, adam=506)
    with gzip.open(path / 'deals.jsonl.gz', 'rt') as f:
        deals = {d['seed']: d for d in map(json.loads, f) if d['panel'] in sizes}
    assert Counter(d['panel'] for d in deals.values()) == sizes
    rows = {k: [None, None] for k in deals}
    intermediate = args.study == 'intermediate'
    with gzip.open(path / ('intermediate.csv.gz' if intermediate else 'results.csv.gz'), 'rt') as f:
        for row in csv.DictReader(f):
            k = row['seed']
            index = ['before', 'after'].index(row['arm'])
            assert rows[k][index] is None and row['panel'] == deals[k]['panel']
            assert all(row[s] == deals[k][s]['id'] for s in ('runner', 'corp'))
            assert row['win'] in ('0', '1', '')
            rows[k][index] = row
    assert all(a and b for a, b in rows.values())
    report(deals, rows)
    if args.base or args.after or args.seed or args.before:
        if not (args.base and args.after):
            parser.error('replay needs both --base and --after')
        if intermediate != bool(args.before):
            parser.error('specify --before only for intermediate replays, where it is required')
        replay(deals, rows, args.base, args.after, args.seed, args.before)
