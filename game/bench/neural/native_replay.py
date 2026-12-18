"""Recheck every accepted choice array against stored TypeScript policy evidence.

This replays the exact compact observation protocol, including forced-pass
bypass. It complements the slower expanded TypeScript replay of recoveries.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys
from time import perf_counter

sys.path.insert(0, str(Path(__file__).resolve().parent))
from native import Manual, POLICY_LIMIT
from native_audit import _verify, audit_games


def cloud_round(path, root, runtime, workers):
    """Check a downloaded transcript against the operator's schedule and TS.

    Use only the registered lists, seed and profile of the original run.
    No downloaded Python, simulator or checkpoint is executed here.
    """
    from cloud_train import LANES, recipe
    lane = path.parent.name
    if lane not in LANES or not re.fullmatch(r'[0-9]{4}\.json', path.name):
        raise ValueError('Expected a numbered cloud round in its original lane')
    plan = recipe(root, lane)
    i = int(path.stem)
    if i >= plan['rounds'] or json.loads((path.parent / 'plan.json').read_bytes()) != plan:
        raise ValueError('Unrecognized cloud plan or iteration')
    source = json.loads((root / lane / 'workload.json').read_bytes())['rounds'][i]
    flags = plan['flags']
    expected = dict(source, parallel=int(flags[flags.index('--parallel') + 1]),
                    forced_passes=True, live_ice=True, subroutines=True, captions=True,
                    run_history=True, mode='policy', warmup=0)
    verify_round(path, expected, runtime, workers)


def verify_round(path, expected, runtime, workers):
    """Bind every accepted choice to a locally generated schedule and referee."""
    if path.read_bytes() != json.dumps(expected).encode():
        raise ValueError('Downloaded schedule differs from trusted round')
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    audit = json.loads(path.with_suffix('.audit.json').read_bytes())
    rows = audit['checked']
    if (not isinstance(rows, list) or not isinstance(choices, list)
            or len(rows) != expected['games'] or len(choices) != len(rows)):
        raise ValueError('Incomplete audit input')
    replayed, disputed = audit['replayed'], audit['disputed']
    if (any(not isinstance(ids, list) or any(type(i) is not int or not 0 <= i < len(rows) for i in ids)
            or len(set(ids)) != len(ids) for ids in (replayed, disputed))
            or not set(disputed).issubset(replayed)):
        raise ValueError('Invalid recovery IDs')
    if any(
            not isinstance(seq, list) or not 0 < len(seq) <= POLICY_LIMIT
            or any(type(a) is not int or not 0 <= a < 32767 for a in seq) for seq in choices):
        raise ValueError('Invalid choice transcript')
    for i, (row, seq) in enumerate(zip(rows, choices, strict=True)):
        if (not isinstance(row, dict) or type(row.get('deal')) is not int or row['deal'] != i
                or row.get('winner') not in ('runner', 'corp') or type(row.get('passes')) is not int
                or type(row.get('steps')) is not int or not 0 <= row['passes'] < row['steps'] <= POLICY_LIMIT
                or row['steps'] != row['passes'] + len(seq)
                or not isinstance(row.get('digest'), str) or not re.fullmatch('[0-9a-f]{64}', row['digest'])):
            raise ValueError(f'Invalid audit evidence on deal {i}')
    results = [dict(i=j, winner=row['winner'], steps=row['steps'], forced_passes=row['passes'])
               for j, row in enumerate(rows)]
    verified = audit_games(path, runtime, workers, results, choices, [r['digest'] for r in rows])
    if rows != verified:
        raise ValueError('Downloaded audit differs from local TypeScript replay')


def drive(sim, choices, *, observe=None):
    """Feed only archived moves to a fresh shadow simulator and retain its complete wire digests."""
    path = sim.workload
    n = sim.spec['games']
    if not sim.shadow or len(choices) != n:
        raise ValueError('Expected one transcript per shadow deal')
    jobs = [dict(index=i, corp='net', runner='net') for i in range(n)]
    config = dict(version=2, parallel=sim.spec['parallel'], maxSteps=POLICY_LIMIT, seed=sim.spec['seed'])
    ends = {}
    start = perf_counter()
    with sim([], config, jobs, None) as driver:
        while driver.remaining[0]:
            frame = driver.receive(0)
            for result in frame['results']:
                ends[result['i']] = result
            if not frame['batch']:
                break
            if observe is not None:
                observe(frame['batch'])
            answers = []
            for i, size in driver.pending:
                k = len(driver.trace[i])
                if k >= len(choices[i]) or type(choices[i][k]) is not int or not 0 <= choices[i][k] < size:
                    raise ValueError(f'Archived move invalid at {path}, deal {i}, choice {k}')
                answers.append(choices[i][k])
            driver.send(0, answers)
    elapsed = perf_counter() - start
    return ends, elapsed


def replay(path, exe, *, observe=None):
    sim = Manual(path, exe, shadow=True)
    n = sim.spec['games']
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    audit = json.loads(path.with_suffix('.audit.json').read_bytes())
    expected = audit['checked']
    replaced = set(audit['replayed'])
    if (len(expected) != n or len(choices) != n or len(replaced) != len(audit['replayed'])
            or not replaced <= set(range(n)) or not set(audit['disputed']) <= replaced):
        raise ValueError('Incomplete reference set')
    for i, (row, seq) in enumerate(zip(expected, choices, strict=True)):
        if (row['deal'] != i or not seq or row['winner'] not in ('corp', 'runner')
                or len(seq) + row['passes'] != row['steps'] or not 0 <= row['passes'] < row['steps'] <= POLICY_LIMIT
                or len(bytes.fromhex(row['digest'])) != 32):
            raise ValueError(f'Malformed reference on deal {i}')
    ends, elapsed = drive(sim, choices, observe=observe)
    passed, unsupported, mismatched = [], [], []
    for i in range(n):
        if ends[i]['winner'] is None:
            unsupported.append(i)
            continue
        try:
            _verify(i, expected[i], ends[i], sim.digests[i])
        except ValueError:
            mismatched.append(i)
        else:
            if sim.trace[i] != choices[i]:
                raise ValueError('Policy replay consumed a different transcript')
            passed.append(i)
    return dict(workload=str(path), games=n, complete=len(passed),
                steps=sum(expected[i]['steps'] for i in passed),
                rows=sum(len(choices[i]) for i in passed),
                recovered=len(replaced.intersection(passed)), unsupported=unsupported, mismatched=mismatched,
                regressions=sorted(set(unsupported+mismatched)-replaced), seconds=elapsed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('lanes', type=Path, nargs='+')
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--cloud', type=Path,
                        help='Original cloud run. Pass numbered downloaded round files instead of lane directories.')
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--audit-workers', type=int, default=4)
    args = parser.parse_args()
    if len(set(p.resolve() for p in args.lanes)) != len(args.lanes):
        parser.error('Repeated lane')
    totals = dict(games=0, complete=0, steps=0, rows=0, recovered=0,
                  unsupported=0, mismatched=0, regressions=0, seconds=0.)
    rounds = []
    for lane in args.lanes:
        if args.cloud:
            rounds.append(lane)
        else:
            recipe = json.loads((lane/'args.json').read_bytes())
            # A resumed segment retains global iteration numbers in a fresh directory.
            start, count = recipe.get('start_iteration', 0), recipe['iterations']
            if type(start) is not int or type(count) is not int or not 0 <= start < count:
                raise ValueError('Invalid iteration range')
            rounds.extend(lane / f'{i:04d}.json' for i in range(start, count))
    if args.cloud and len({(p.parent.name, p.name) for p in rounds}) != len(rounds):
        parser.error('Repeated cloud round')
    for path in rounds:
        if args.cloud:
            cloud_round(path, args.cloud, args.runtime, args.audit_workers)
        report = replay(path, args.exe)
        print(json.dumps(report), flush=True)
        for key in totals:
            x = report[key]
            totals[key] += len(x) if isinstance(x, list) else x
    print(json.dumps(dict(exe_sha256=hashlib.sha256(args.exe.read_bytes()).hexdigest(), **totals)))
    if totals['complete'] != totals['games']:
        sys.exit(1)


if __name__ == '__main__':
    main()
