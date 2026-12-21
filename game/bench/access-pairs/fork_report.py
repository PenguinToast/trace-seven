"""Summarize the matched decisions or verify them by replay."""
import argparse
import gzip
import hashlib
import json
import subprocess
from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory

here = Path(__file__).resolve().parent
panels = ['nrdb', 'cross', 'reboot', 'adam']


def read(name, folder=here):
    with gzip.open(folder / (name + '.jsonl.gz'), 'rt') as stream:
        rows = list(map(json.loads, stream))
    keyed = {r['seed']: r for r in rows}
    assert len(keyed) == len(rows), name
    return keyed


def metrics(row, arm):
    fork, record = row['target'], row[arm]
    site, goals = fork['site'], fork['goals']
    current, *later = record['runs']
    end, finish = record['end'], record['finish']

    def successful(run, sites):
        outcome = run.get('outcome', {})
        return outcome.get('kind') == 'success' and outcome['server'] in sites

    def accessed(run, sites):
        return any(s in sites for s, _, _ in run['access'])

    first = successful(current, [site])
    access = accessed(current, [site])
    won_first = access and current.get('winner') == 'runner'
    reached = any(successful(run, goals) for run in later)
    got_goal = any(accessed(run, goals) for run in later)
    goal_steals = sum(s in goals for run in later for s, _ in run['steal'])
    stole_goal = goal_steals > 0
    steals = sum(len(run['steal']) for run in record['runs'] + [record['offRun']])
    choice = record['choice']
    exits = [label for label in choice.get('sequence', [])
             if label.split(' ')[0] in ('jack', 'access', 'reward', 'stop')]
    planned = (choice['kind'] == 'continue' and choice.get('itinerary', {}).get('visits', 0) >= 2 and
               exits[:1] == ['access ' + site] and any('access ' + goal in exits[1:] for goal in goals))
    return {
        'chose jack-out': choice['kind'] == 'jack-out',
        'planned both accesses': planned,
        'planned and accessed both': planned and access and got_goal,
        'planned both and accessed both or won first': planned and ((access and got_goal) or won_first),
        'first success': first,
        'first access': access,
        'first individually logged access': site in current.get('shown', []),
        'first access of a previously unaccessed card': any(s == site and fresh for s, _, fresh in current['access']),
        'first steal': any(s == site for s, _ in current['steal']),
        'won on first breach': won_first,
        'later goal attempt': any(run['site'] in goals for run in later),
        'later goal success': reached,
        'later goal access': got_goal,
        'later goal steal': stole_goal,
        'agendas stolen at later goals': goal_steals,
        'later goal access or first win': got_goal or won_first,
        'both successes': first and reached,
        'both accesses': access and got_goal,
        'both accesses in consecutive runs': access and bool(later) and accessed(later[0], goals),
        'both accesses or first win': (access and got_goal) or won_first,
        'first access and later goal steal': access and stole_goal,
        'any steal this turn': steals > 0,
        'agendas stolen': steals,
        'points gained': end['points'] - fork['board']['points'],
        'credits left': end['bank'],
        'cards left in hand': end['grip'],
        'tags left': end['tags'],
        'won this turn': end.get('winner') == 'runner',
        'flatlined this turn': end.get('condition') == 'flatline',
        'eventual win': finish['winner'] == 'runner' if finish['winner'] else None,
    }


def report(rows, first, second):
    values = [(metrics(r, first), metrics(r, second)) for r in rows]
    if not values:
        return
    print(len(rows), 'pairs', first, second, 'more', 'fewer')
    for name in values[0][0]:
        pairs = [(a[name], b[name]) for a, b in values if a[name] is not None and b[name] is not None]
        if len(pairs) != len(values):
            print('excluding', len(values) - len(pairs), 'incomplete pairs from', name)
        print(name, sum(a for a, b in pairs), sum(b for a, b in pairs),
              sum(b > a for a, b in pairs), sum(b < a for a, b in pairs))


def followup(rows):
    continuing = [row for row in rows if row['updated']['choice']['kind'] == 'continue']
    comparisons = [(metrics(r, 'baseline'), metrics(r, 'updated')) for r in continuing]
    lost = [(a, b) for a, b in comparisons if a['later goal steal'] and not b['later goal steal']]
    gained = sum(b['later goal steal'] and not a['later goal steal'] for a, b in comparisons)
    print('continued', len(continuing), 'gained later steal', gained, 'lost later steal', len(lost),
          'lost but stole elsewhere or won this turn',
          sum(b['any steal this turn'] or b['won this turn'] for _, b in lost))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--stock', type=Path, help='baseline game directory')
    parser.add_argument('--updated', type=Path, help='updated game directory')
    study = parser.add_mutually_exclusive_group()
    study.add_argument('--control', type=Path, help='updated game with the first access projection restricted')
    study.add_argument('--symmetric', action='store_true', help='study actual proposals from both pilots')
    parser.add_argument('--seed', help='inspect a single registered decision')
    parser.add_argument('--all', action='store_true', help='rescreen all shuffles, including those without a fork')
    args = parser.parse_args()
    paths = (args.stock, args.updated, '--symmetric' if args.symmetric else args.control)
    if (args.all or args.stock or args.updated or args.control) and not all(paths):
        parser.error('replays require --stock, --updated and either --control or --symmetric')
    folder = here.parent / 'access-exits' if args.symmetric else here
    cases, deals = read('forks', folder), read('deals', folder)
    if args.symmetric:
        for seed, row in cases.items():
            bit = hashlib.sha256(('fork-path-' + seed).encode()).digest()[-1] & 1
            assert row['driver'] == ('updated' if bit else 'baseline')
            assert row[row['driver']]['choice']['kind'] == 'jack-out'
        included = ['nrdb', 'new', 'oldr', 'reboot', 'adam']
    else:
        # Frozen from the baseline decision logs before testing the candidate.
        selection = ''.join(f"{k} {cases[k]['target']['d']}\n" for k in sorted(cases))
        assert hashlib.sha256(selection.encode()).hexdigest() == '1844152b171f7e367b1edafcf2d6c31a4be9615d767bc55b6dca724d69396974'
        included = panels
    assert all(deals[k]['panel'] in included for k in cases)
    if args.seed:
        cases = {args.seed: cases[args.seed]}
        print(json.dumps(cases[args.seed], indent=2))
    if args.stock:
        seeds = list(deals if args.all and not args.seed else cases)
        with TemporaryDirectory() as folder:
            filename = Path(folder) / 'games.jsonl'
            for offset in range(0, len(seeds), 30):
                batch = seeds[offset:offset + 30]
                filename.write_text(''.join(json.dumps(deals[k]) + '\n' for k in batch))
                output = subprocess.check_output([
                    here.parents[1] / 'with-bun', 'bun', '--smol', here / 'fork.mjs',
                    *paths, filename,
                ], text=True)
                results = list(map(json.loads, output.splitlines()))
                assert results == [cases[k] for k in batch if k in cases], batch
        print('Verified', len(seeds), 'deals')
    for cohort in [*included, 'main']:
        names = set(included) - {'adam', 'cross'} if cohort == 'main' else {cohort}
        rows = [row for seed, row in cases.items() if deals[seed]['panel'] in names]
        print(cohort)
        report(rows, 'baseline', 'updated')
        followup(rows)
        if args.symmetric:
            print('driver, baseline action, updated action', Counter(
                (r['driver'], r['baseline']['choice']['kind'], r['updated']['choice']['kind']) for r in rows))
            for arm, forced in [('baseline', 'forceBase'), ('updated', 'forceUpdate')]:
                for action in ('jack-out', 'continue'):
                    print(arm, 'chose', action)
                    report([r for r in rows if r[arm]['choice']['kind'] == action], arm, forced)
        else:
            report(rows, 'control', 'updated')
            report([r for r in rows if r['updated']['choice']['kind'] == 'jack-out'], 'updated', 'force')


if __name__ == '__main__':
    main()
