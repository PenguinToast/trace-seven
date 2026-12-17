"""Describe visible Runner equipment and run outcomes in two matched development audits."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from run_audit import OPPONENTS, candidate_index, jobs

TRANSFER = tuple(name for name in OPPONENTS if name != 'hard')
MEASURED = ('credits', 'corpCredits', 'grip', 'tags', 'programs', 'ice', 'rezzed', 'roots', 'advancement')


def rate(n, d):
    return n / d if d else None


def classify(runs, programs):
    """Recompute last same-turn access per declared destination, including old logs."""
    accessed = {}
    for run in runs:
        before = run.get('before')
        key = run['turn'], run['server']
        prior = accessed.get(key)
        if run['accesses']:
            accessed[key] = run
        remote = run['server'].startswith('remote')
        groups = ['all']
        breaker = None
        if before:
            if (before['turn'], before['server']) != key:
                raise ValueError('Snapshot does not match the declared run')
            breaker = any(programs[p['id']] for p in before['programs'])
            groups.append('breaker' if breaker else 'noBreaker')
            if before['rezzed']:
                groups.append('rezzed')
            if remote and before['advancement'] > 0:
                groups.append('advancedRemote')
                if before['rezzed']:
                    groups.append('advancedRemoteRezzed')
        if prior and (remote or run['server'] == 'archives'):
            target = 'remote' if remote else 'archives'
            groups.append(target + 'Revisit')
            old = prior.get('before')
            if old and before:
                groups.append(target + 'Comparable')
                if all(old[k] == before[k] for k in MEASURED):
                    groups.append(target + 'Unchanged')
        yield run, breaker, groups


def describe(items):
    n = len(items)
    measured = sum(b is not None for _, b in items)
    equipped = sum(b is True for _, b in items)
    accessed = sum(r['accesses'] > 0 for r, _ in items)
    stole = sum(r['steals'] > 0 for r, _ in items)
    return dict(runs=n, measured=measured, withBreaker=equipped, breakerRate=rate(equipped, measured),
                accessed=accessed, accessRate=rate(accessed, n), stole=stole, stealRate=rate(stole, n),
                accesses=sum(r['accesses'] for r, _ in items), steals=sum(r['steals'] for r, _ in items))


def summarize(rows, programs):
    groups = {k: [] for k in ('all', 'breaker', 'noBreaker', 'rezzed', 'advancedRemote',
                              'advancedRemoteRezzed', 'archivesRevisit', 'archivesComparable',
                              'archivesUnchanged', 'remoteRevisit', 'remoteComparable', 'remoteUnchanged')}
    equipped = no_runs = missing = capped = 0
    for row in rows:
        attempts = list(classify(row['audit']['runs'], programs))
        no_runs += not attempts
        missing += any(b is None for _, b, _ in attempts)
        equipped += any(b for _, b, _ in attempts)
        if not row['outcome'].get('winner'):
            capped += 1
            continue
        for run, b, tags in attempts:
            for tag in tags:
                groups[tag].append((run, b))
    return dict(scheduled=len(rows), deals=len({r['deal'] for r in rows}), capped=capped,
                noRunGames=no_runs, gamesMissingSnapshots=missing, gamesWithBreaker=equipped,
                gameBreakerRate=rate(equipped, len(rows)),
                **{k: describe(items) for k, items in groups.items()})


def report(scratch, imitation):
    cards = json.loads((Path(__file__).resolve().parents[2] / 'data/cards.json').read_text(encoding='utf8'))
    programs = {c['id']: 'icebreaker' in c['subtypes'] for c in cards if c['type'] == 'program'}
    lineups, lanes, settings = {}, {}, None
    for name, directory in [('scratch', scratch), ('imitation', imitation)]:
        plan = json.loads((directory / 'plan.json').read_text(encoding='utf8'))
        cfg, opponents = plan['config'], plan['opponents']
        if (plan['kind'] != 'development-run-audit' or cfg['pool'] != 'dev' or not cfg['runAudit']
                or plan['games'] < 1 or sorted(opponents) != sorted(OPPONENTS)):
            raise ValueError('Expected a full four-opponent development audit')
        net = plan['checkpoints'].pop('net')
        if settings is not None and settings != plan:
            raise ValueError('Mismatched audit settings or frozen opponent')
        settings = plan
        groups = {}
        for opponent in opponents:
            group = groups[opponent] = []
            expected = jobs(opponent, plan['start'], plan['games'])
            with (directory / f'{opponent}.jsonl').open(encoding='utf8') as stream:
                for local, (job, row) in enumerate(zip(expected, map(json.loads, stream), strict=True)):
                    idx, end = job['index'], row['outcome']
                    lineup = end['schedule'], end['lists'], end['corp'], end['runner']
                    if (any(row[k] != v for k, v in job.items()) or row['local'] != local
                            or row['deal'] != f"{cfg['seed']}/{idx}" or end['i'] != candidate_index(opponent, local)
                            or not all(s.startswith('dev-') for s in end['schedule'])
                            or lineups.setdefault(idx, lineup) != lineup
                            or (end.get('winner') not in ('corp', 'runner') and end.get('step_cap') != cfg['maxSteps'])):
                        raise ValueError('Invalid or mismatched development game')
                    if job['runner'] == 'net':
                        group.append(row)
        groups['transfer'] = [r for k in TRANSFER for r in groups[k]]
        lanes[name] = dict(checkpoint=net, **{k: summarize(g, programs) for k, g in groups.items()})
    return dict(settings=settings, lanes=lanes, transfer=TRANSFER, unchangedFields=MEASURED, notes=[
        'A printed icebreaker in the visible rig at any commitment may be hosted, inactive or unaffordable.',
        'Game presence includes all scheduled Runner games, even no runs, missing observations and caps.',
        'Run outcomes exclude capped games. Rates pool counts across games. Long games can contribute more runs.',
        'Accessed and stole count runs with at least one event, including automatic or redirected accesses.',
        'A revisit follows the last access-producing run declared at that target on the same turn.',
        'Comparable requires both snapshots. Unchanged ignores clicks, hidden cards and unmeasured public changes.',
        'A visible advancement counter does not establish agenda identity. These observations cannot establish causality.',
    ])


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('scratch', type=Path)
    parser.add_argument('imitation', type=Path)
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args(argv)
    data = report(args.scratch, args.imitation)
    if args.json:
        print(json.dumps(data, indent=2, allow_nan=False))
        return
    print('Lane Opponent Games-with-breaker/scheduled Capped | Runs/accessed/stole per column')
    keys = ('all', 'advancedRemote', 'rezzed', 'archivesRevisit', 'remoteRevisit',
            'archivesUnchanged', 'remoteUnchanged')
    print('Run columns:', *keys)
    for lane, groups in data['lanes'].items():
        for opponent in ('transfer', *OPPONENTS):
            g = groups[opponent]
            print(lane, opponent, f"{g['gamesWithBreaker']}/{g['scheduled']}", g['capped'],
                  *(f"{g[k]['runs']}/{g[k]['accessed']}/{g[k]['stole']}" for k in keys))
    print(*data['notes'], sep='\n')


if __name__ == '__main__':
    main()
