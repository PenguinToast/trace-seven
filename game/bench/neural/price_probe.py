"""Check the actual break-price threshold in matched, artificial late games.

Pass a frozen policy both seats, changing only its starting Runner credits.
At each price play normally, start the remote run now, or take one credit
then attempt the same remote. Price and outcome are outside the policy.
"""
import argparse
from contextlib import contextmanager
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from panel import digest
from plans import CREDIT_ARMS, FUNDING_ARMS, Triples, comparison
from workers import WorkerPool, rollout

BUDGETS = dict(short=-1, exact=0, spare=1)
KEYS = ('turn', 'breaker', 'guard', 'required')


def completed(games, triples, offset, arms=CREDIT_ARMS):
    if len(games) != len(triples) * 3:
        raise ValueError('Missing game in price comparison')
    for j, row in enumerate(triples):
        event = row['event']
        group = games[3*j:3*j+3]
        first = group[0]['exercise']
        if (not event or first['variant'] != 'installed' or event['turn'] != first['turn']
                or event['clicks'] != 2 or event['stratum'] != 'visible' or event['ice'] != 1
                or first['required'] < 1 or event['credits'] != first['required'] + offset):
            raise ValueError(f"Wrong opening for deal {row['index']}")
        for arm, game in zip(arms, group, strict=True):
            exercise = game['exercise']
            if (exercise['variant'] != 'installed' or any(first[k] != exercise[k] for k in KEYS)
                    or game.get('winner') not in ('corp', 'runner')
                    or exercise['wonFirstTurn'] and game['winner'] != 'runner'):
                raise ValueError('Inconsistent or incomplete price intervention')
            row[arm].update({k: exercise[k] for k in ('attacked', 'broke', 'stole', 'wonFirstTurn')})
        row.update({k: first[k] for k in KEYS})
        yield row


def compare(data, y, x):
    # Use the ordinary paired whole-deal bootstrap for both binary endpoints.
    decisions = [dict(index=i, a=dict(winner='runner' if a else 'corp'),
                      b=dict(winner='runner' if b else 'corp'))
                 for i, (a, b) in enumerate(zip(y, x, strict=True))]
    if len(decisions) != len(data):
        raise ValueError('Incomplete metric')
    return comparison(decisions, 'a', 'b')


def report(rows, arms=CREDIT_ARMS):
    if (not rows or len({r['index'] for r in rows}) != len(rows)
            or any(set(r) != {'index', *BUDGETS} for r in rows)):
        raise ValueError('Expected every position in all three budgets exactly once')
    for r in rows:
        ref = r['short']
        for name, offset in BUDGETS.items():
            entry = r[name]
            if (entry['index'] != r['index'] or any(entry[k] != ref[k] for k in (*KEYS, 'lists'))
                    or entry['event']['site'] != ref['event']['site']
                    or entry['event']['credits'] != ref['required'] + offset):
                raise ValueError('Misaligned paired exercise')
    result = dict(positions=len(rows), prices=dict(Counter(r['exact']['required'] for r in rows)))
    for name in BUDGETS:
        group = [r[name] for r in rows]
        events = [g['event'] for g in group]
        totals = {}
        for arm in arms:
            totals[arm] = {k: sum(g[arm][k] for g in group) for k in ('attacked', 'broke', 'stole', 'wonFirstTurn')}
            totals[arm]['won'] = sum(g[arm]['winner'] == 'runner' for g in group)
        result[name] = dict(totals=totals, follow=dict(Counter(e['follow'] for e in events)),
                            first={k: sum(e['sampled'] == e[k] for e in events) for k in ('attack', 'credit')})
        for arm, ref in [('funded', arms[1]), ('funded', 'baseline'), (arms[1], 'baseline')]:
            result[name][arm + '_vs_' + ref] = dict(
                first_turn=compare(rows, (g[arm]['wonFirstTurn'] for g in group),
                                   (g[ref]['wonFirstTurn'] for g in group)),
                terminal=comparison(group, arm, ref))
    for action in ('attack', 'credit'):
        chosen = {name: [r[name]['event']['sampled'] == r[name]['event'][action] for r in rows]
                  for name in BUDGETS}
        result[action] = dict(crossing=compare(rows, chosen['exact'], chosen['short']),
                              extra=compare(rows, chosen['spare'], chosen['exact']))
    return result


def run(args):
    import torch
    from arena import play
    from model import load, schema
    if (args.out.exists() or args.parallel % args.workers or args.games % args.parallel
            or not args.deals.strip() or args.deals.strip().lower().startswith('confirm')):
        raise ValueError('Use a fresh training seed, output and whole batches')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(17)
    spec = schema(2, args.runtime)
    weights = digest(args.checkpoint)
    model, ck = load(args.checkpoint, spec, 'cpu')
    meta = ck['metadata']
    if type(meta.get('teacher_free')) is not bool or meta.get('games', 0) <= 0:
        raise ValueError('Expected a frozen self-play checkpoint')
    config = dict(pool='varied', seed=args.deals, parallel=3*args.parallel, workers=args.workers,
                  runtime=args.runtime, maxSteps=3000, version=2, selective=True, binary=True, headless=True,
                  temperature=.6, deterministic=True, breakerProbe='installed')
    rows = [dict(index=i) for i in range(args.games)]
    arms = FUNDING_ARMS if args.free_second else CREDIT_ARMS
    with WorkerPool() as pool:
        for name, offset in BUDGETS.items():
            for start in range(0, args.games, args.parallel):
                jobs = [dict(index=i, corp='net', runner='net')
                        for i in range(start, start+args.parallel) for _ in range(3)]
                triples = None

                @contextmanager
                def simulator(*params):
                    nonlocal triples
                    with rollout(*params) as driver:
                        triples = Triples(driver, jobs, args.deals, {}, credit_first=True, credit_only=args.free_second)
                        yield triples

                games, paths = play(dict(config, breakerOffset=offset), jobs, {'net': model},
                                    sample=True, record=False, pool=pool, simulator=simulator)
                if paths:
                    raise ValueError('Price interventions must not generate training data')
                for g in completed(games, list(triples.results(games)), offset, arms):
                    rows[g['index']][name] = g
            print(name, args.games, flush=True)
    if weights != digest(args.checkpoint):
        raise ValueError('Checkpoint changed')
    summary = report(rows, arms)
    result = dict(config=config, games=meta['games'], teacher_free=meta['teacher_free'], sha256=weights,
                  policy_seed=17, encoder=spec['encoder'], torch=str(torch.__version__), arms=arms, summary=summary, rows=rows)
    with args.out.open('x') as f:
        json.dump(result, f, allow_nan=False)
    print(json.dumps(summary))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('checkpoint', type=Path)
    p.add_argument('out', type=Path)
    p.add_argument('--deals', default='price-a')
    p.add_argument('--games', type=positive, default=432)
    p.add_argument('--runtime', default='bun')
    p.add_argument('--free-second', action='store_true',
                   help='Replace immediate attack with one credit then normal policy play')
    p.add_argument('--parallel', type=positive, default=48)
    p.add_argument('--workers', type=positive, default=2)
    run(p.parse_args())
