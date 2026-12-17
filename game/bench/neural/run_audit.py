"""Measure fresh Runner decisions on matched dev deals. No controls, training or promotion."""
import argparse
from collections import Counter, defaultdict
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive

OPPONENTS = ('guarded', 'past', 'medium', 'hard')


def jobs(opponent, start, games):
    """Exact order of the challenger group in a split train.py evaluation."""
    return [dict(index=i, corp=c, runner=r)
            for i in range(start, start + games)
            for c, r in (('net', opponent), (opponent, 'net'))]


def candidate_index(opponent, local):
    # A Hard-vs-Hard opening has one shared baseline, other matchups have two.
    i, seat = divmod(local, 2)
    return i * (3 if opponent == 'hard' else 4) + 1 + seat * (1 if opponent == 'hard' else 2)


def signals(a, b):
    """Observable favorable changes since commitment, not estimates of run value."""
    changes = []
    for key, direction in [('credits', 1), ('grip', 1), ('tags', -1), ('corpCredits', -1), ('ice', -1)]:
        if direction * (b[key] - a[key]) > 0:
            changes.append(key)
    if len(b['rezzed']) < len(a['rezzed']):
        changes.append('fewerRezzed')
    before = Counter(p['id'] for p in a['programs'])
    if Counter(p['id'] for p in b['programs']) - before:
        changes.append('newProgram')
    for field, keys, sign in [('programs', ('strength', 'virus', 'power'), 1), ('rezzed', ('strength',), -1)]:
        for key in keys:
            def values(snapshot):
                out = Counter()
                for p in snapshot[field]:
                    out[p['id']] += p.get(key, 0)
                return out
            left, right = values(a), values(b)
            if any(sign * (right[k] - left[k]) > 0 for k in left.keys() & right.keys()):
                changes.append(field + '.' + key)
    return changes


def annotate(runs):
    """Only the last completed attempt at this server on this turn qualifies.

    Different targets may intervene. A successful run, including a breach
    replacement without an access, resets this server's failure history.
    """
    previous = {}
    accessed = {}
    out = []
    for i, raw in enumerate(runs):
        r = dict(raw)
        key = (r['turn'], r['server'])
        # Independent of retry status. Target means the declared server.
        # A replacement or redirect can access somewhere else.
        if key in accessed:
            r['afterAccess'] = accessed[key]
        if r['accesses']:
            accessed[key] = i
        j = previous.get(key)
        if j is not None and not runs[j]['success'] and runs[j]['outcome'] != 'capped':
            old = runs[j]
            retry = dict(prior=j, consecutive=i == j + 1,
                         basic=old['kind'] == r['kind'] == 'basic')
            a, b = old.get('before'), r.get('before')
            if a and b:
                retry['nextAction'] = b['action'] == a['action'] + 1
                retry['improvements'] = signals(a, b)
                retry['changes'] = [k for k in ('credits', 'corpCredits', 'grip', 'tags', 'programs',
                                                'ice', 'rezzed', 'roots', 'advancement') if a[k] != b[k]]
                retry['creditDelta'] = b['credits'] - a['credits']
                retry['clickDelta'] = b['clicks'] - a['clicks']
                if 'after' in old:
                    retry['creditsSinceStop'] = b['credits'] - old['after']['credits']
            r['retry'] = retry
        previous[key] = i
        out.append(r)
    return out


def describe(runs):
    n = len(runs)
    rows = [r['before'] for r in runs if r.get('before')]
    successes = sum(r['success'] for r in runs)
    return dict(runs=n, snapshots=len(rows), successes=successes,
                successRate=successes / n if n else None,
                accessed=sum(r['accesses'] > 0 for r in runs), accesses=sum(r['accesses'] for r in runs),
                stole=sum(r['steals'] > 0 for r in runs), steals=sum(r['steals'] for r in runs),
                stolenPoints=sum(r['stolenPoints'] for r in runs), pointGain=sum(r['pointGain'] for r in runs),
                flatlines=sum(r['flatline'] for r in runs), endings=dict(Counter(r['outcome'] for r in runs)),
                advanced=sum(r['advancement'] > 0 for r in rows),
                rezzed=sum(bool(r['rezzed']) for r in rows),
                meanBefore={key: statistics.mean(b[key] for b in rows) if rows else None
                            for key in ('turn', 'clicks', 'credits', 'grip', 'ice', 'advancement')})


def summary(rows):
    # Censored games retain their raw traces but contribute no outcome rates.
    games = [x for x in rows if x['outcome'].get('winner')]
    runs = [r for x in games for r in x['audit']['runs']]
    revisits = [r for r in runs if 'afterAccess' in r]
    basic = [r for r in runs if r['kind'] == 'basic']
    retries = [r for r in runs if 'retry' in r]
    repeated = [r for r in retries if r['retry']['basic']]
    measured = [r for r in repeated if 'changes' in r['retry']]
    immediate = [r for r in measured if r['retry']['nextAction']]
    opportunities = [r for r in basic if not r['success'] and r.get('after', {}).get('clicks', 0) > 0]
    turns = sum(x['audit']['runnerTurns'] for x in games)
    result = dict(scheduled=len(rows), complete=len(games), capped=len(rows) - len(games),
                  runnerWins=sum(x['outcome']['winner'] == 'runner' for x in games),
                  flatlineGames=sum(x['outcome']['reason'] == 'flatline' for x in games),
                  runnerTurns=turns, runsPerTurn=len(runs) / turns if turns else None,
                  actionWindows=sum(x['audit']['actions'] for x in games),
                  gamesWithBasicRetry=sum(any(r.get('retry', {}).get('basic') for r in x['audit']['runs'])
                                          for x in games),
                  failedBasic=sum(not r['success'] for r in basic),
                  failedBasicWithClicksLeft=len(opportunities),
                  retryFraction=len(repeated) / len(basic) if basic else None,
                  allRuns=describe(runs), sameTurnRetries=describe(retries), basicRetries=describe(repeated),
                  consecutiveBasicRetries=describe([r for r in repeated if r['retry']['consecutive']]),
                  nextActionBasicRetries=describe(immediate),
                  nextActionUnchanged=describe([r for r in immediate if not r['retry']['changes']]),
                  withImprovement=describe([r for r in measured if r['retry']['improvements']]),
                  noImprovement=describe([r for r in measured if not r['retry']['improvements']]),
                  onlyCorpSpent=describe([r for r in measured if r['retry']['improvements'] == ['corpCredits']]),
                  unchanged=describe([r for r in measured if not r['retry']['changes']]),
                  improvementCounts=dict(Counter(k for r in measured for k in r['retry']['improvements'])))
    def target(r):
        return 'remote' if r['server'].startswith('remote') else r['server']
    for group, key in [('byTarget', target), ('afterAccessByTarget', target),
                       ('byKind', lambda r: r['kind']),
                       ('byClicks', lambda r: str(r.get('before', {}).get('clicks', 'unobserved'))),
                       ('byTurn', lambda r: '1-3' if r['turn'] <= 3 else '4-8' if r['turn'] <= 8 else '9+'),
                       ('byAdvancement', lambda r: 'unobserved' if 'before' not in r else
                        'advanced' if r['before']['advancement'] else 'none'),
                       ('byVisibleIce', lambda r: 'unobserved' if 'before' not in r else
                        'rezzed' if r['before']['rezzed'] else 'unrezzed' if r['before']['ice'] else 'open')]:
        buckets = defaultdict(list)
        for r in revisits if group == 'afterAccessByTarget' else runs:
            buckets[key(r)].append(r)
        result[group] = {k: describe(v) for k, v in sorted(buckets.items())}
    return result


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(args):
    if args.start < 0 or not args.deals or args.deals.startswith('confirm'):
        raise ValueError('Use a development deal prefix and a nonnegative start')
    if not math.isfinite(args.temperature) or args.temperature <= 0:
        raise ValueError('Expected a positive finite temperature')
    if len(set(args.opponents)) != len(args.opponents):
        raise ValueError('Duplicate opponent')
    if 'past' in args.opponents and not args.past:
        raise ValueError('Supply --past for the frozen opponent')
    if args.directory.exists():
        raise FileExistsError('Choose a fresh audit directory')
    if args.deterministic:
        os.environ['CUBLAS_WORKSPACE_CONFIG'] = ':4096:8'
    import torch
    from arena import play
    from model import checkpoint_version, load, schema
    from train import reference_hash
    from workers import WorkerPool
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(args.deterministic)
    torch.set_float32_matmul_precision('high')
    torch.manual_seed(args.seed)
    device = torch.device(args.device)
    spec = schema(checkpoint_version(args.checkpoint), args.runtime)
    checkpoints = {'net': args.checkpoint}
    if 'past' in args.opponents:
        checkpoints['past'] = args.past
    hashes = {p: digest(path) for p, path in checkpoints.items()}
    if hashes.get('past') == hashes['net']:
        raise ValueError('Expected a different frozen opponent')
    nets = {p: load(path, spec, device)[0] for p, path in checkpoints.items()}
    if args.rd_penalty:
        if args.run_update:
            raise ValueError('Apply one intervention per audit')
        from rd_probe import RepeatProbe
        nets['net'] = RepeatProbe(nets['net'], args.rd_penalty)
    if args.run_update:
        from run_update import apply_update
        apply_update(nets['net'], args.run_update, hashes['net'], args.deals)
        hashes['run_update'] = digest(args.run_update)
    config = dict(pool='dev', seed=args.deals, runAudit=True, version=spec['version'],
                  parallel=args.parallel, workers=args.workers, groups=args.groups, maxSteps=args.max_steps,
                  runtime=args.runtime, binary=args.binary, headless=args.headless, manual=args.manual,
                  selective=args.selective, deterministic=args.deterministic,
                  temperature=args.temperature if args.sample else 1.)
    plan = dict(kind='development-run-audit', config=config, start=args.start, games=args.games,
                opponents=args.opponents, seed=args.seed, sample=args.sample, checkpoints=hashes,
                reference=reference_hash(), device=args.device, torch=str(torch.__version__),
                analysis=digest(Path(__file__)), update_code=digest(Path(__file__).with_name('run_update.py')))
    plan.update(rd_penalty=args.rd_penalty, rd_code=digest(Path(__file__).with_name('rd_probe.py')))
    args.directory.mkdir(parents=True, exist_ok=False)
    (args.directory / 'plan.json').write_text(json.dumps(plan, indent=2), encoding='utf8')
    report, lineups = {}, {}
    with WorkerPool() as workers:
        for opponent in args.opponents:
            torch.manual_seed(args.seed)
            group = jobs(opponent, args.start, args.games)
            pilots = nets if opponent == 'past' else {'net': nets['net']}
            outcomes, trajectories = play(config, group, pilots, args.sample, pool=workers)
            if trajectories:
                raise ValueError('Unexpected training data')
            rows = []
            for local, (job, outcome) in enumerate(zip(group, outcomes, strict=True)):
                idx = job['index']
                layout = (outcome['schedule'], outcome['lists'], outcome['corp'], outcome['runner'])
                if (outcome['i'] != local or layout != lineups.setdefault(idx, layout)
                        or not all(s.startswith('dev-') for s in outcome['schedule'])):
                    raise ValueError('Mismatched development lineup')
                if not outcome.get('winner') and outcome.get('step_cap') != args.max_steps:
                    raise ValueError('Missing terminal outcome')
                audit = outcome.pop('runAudit')
                audit['runs'] = annotate(audit['runs'])
                outcome['i'] = candidate_index(opponent, local)
                rows.append(dict(job, deal=f'{args.deals}/{idx}', local=local, outcome=outcome, audit=audit))
            with (args.directory / f'{opponent}.jsonl').open('x', encoding='utf8') as f:
                for row in rows:
                    print(json.dumps(row, allow_nan=False), file=f)
            report[opponent] = {}
            for side in ('corp', 'runner'):
                stats = summary([x for x in rows if x[side] == 'net'])
                report[opponent][side] = stats
                print(opponent, side, 'complete', stats['complete'], 'runs', stats['allRuns']['runs'],
                      'basic retries', stats['basicRetries']['runs'], 'without improvement',
                      stats['noImprovement']['runs'], flush=True)
    (args.directory / 'summary.json').write_text(json.dumps(report, indent=2, allow_nan=False), encoding='utf8')
    return report


def arguments(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory', type=Path)
    p.add_argument('--checkpoint', type=Path, required=True)
    p.add_argument('--past', type=Path)
    p.add_argument('--run-update', type=Path, help='apply a frozen Runner logit adjustment during this audit')
    p.add_argument('--rd-penalty', type=float, default=0., help='subtract from known non-agenda R&D repeat logits')
    p.add_argument('--opponents', nargs='+', choices=OPPONENTS, default=OPPONENTS)
    p.add_argument('--games', type=positive, default=48, help='per seat and opponent')
    p.add_argument('--deals', default='dev-run-audit-1', help='fixed match seed prefix')
    p.add_argument('--seed', type=int, default=17, help='policy seed')
    p.add_argument('--start', type=int, default=0)
    p.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    p.add_argument('--sample', action=argparse.BooleanOptionalAction, default=True)
    p.add_argument('--temperature', type=float, default=.6)
    p.add_argument('--runtime', default='node')
    p.add_argument('--parallel', type=positive, default=192)
    p.add_argument('--workers', type=positive, default=6)
    p.add_argument('--groups', type=positive, default=1)
    p.add_argument('--max-steps', type=positive, default=3000)
    for key in ('headless', 'binary', 'manual', 'selective', 'deterministic'):
        p.add_argument('--' + key, action='store_true')
    return p.parse_args(argv)


if __name__ == '__main__':
    run(arguments())
