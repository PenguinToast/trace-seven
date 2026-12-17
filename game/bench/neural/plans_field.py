"""Frozen action plans against the dev field. Replay every candidate triple, no PPO or control seats."""
import argparse
from collections import Counter, defaultdict
from contextlib import contextmanager
import json
import os
from pathlib import Path
import sys
from time import perf_counter

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from controls import _lineup, runtime_identity
from panel import digest
from plans import ARMS, Triples, breaker_types
from scorecard import SIDES, TRANSFER
from workers import WorkerPool, rollout

LANES = ('scratch', 'imitation')
FIELD = (*TRANSFER, 'hard')
SEED = 17
LIMIT = 3000
PAIRS = (('install', 'baseline'), ('attack', 'baseline'), ('install', 'attack'))


def check_result(game):
    if type(game['steps']) is not int or not 0 < game['steps'] <= LIMIT:
        raise ValueError('Unexpected game length')
    if game.get('winner') in SIDES and 'step_cap' not in game:
        return
    if ('winner' not in game and 'reason' not in game and type(game.get('step_cap')) is int
            and game['step_cap'] == game['steps'] == LIMIT
            and type(game.get('turns')) is int and game['turns'] > 0):
        return
    raise ValueError('Missing outcome or unverified cap')


def results(driver, games, lane, opponent, arms=ARMS):
    """Keep the simulation's identity/list labels and evidence for every actual cap."""
    for i, game in enumerate(games):
        if game['i'] != i:
            raise ValueError('Unmatched simulator job')
        check_result(game)
    for j, row in enumerate(driver.results(games)):
        triple = games[3*j:3*j+3]
        lineup = _lineup(triple[0], 'dev')
        for name, game in zip(arms, triple, strict=True):
            if _lineup(game, 'dev') != lineup:
                raise ValueError('Lineup changed between interventions')
            if 'step_cap' in game:
                row[name].update(step_cap=LIMIT, turns=game['turns'])
        if row.get('event') and row['event'].get('follow') == 'incomplete':
            row['event']['follow'] = 'step-cap'
        yield dict(row, lane=lane, opponent=opponent, corp=lineup[0], runner=lineup[1], schedule=lineup[3])


def paired(rows, arm, reference, seat='runner'):
    """Each resampled opening carries its entire field, including zero changes."""
    deltas = Counter()
    signs = Counter()
    for row in rows:
        d = int(row[arm]['winner'] == seat) - int(row[reference]['winner'] == seat)
        deltas[row['index']] += d
        signs[d] += 1
    n = len(rows)
    result = dict(gained=signs[1], lost=signs[-1], tied=signs[0], deals=len(deltas),
                  pp=round(100*(signs[1]-signs[-1])/n, 2) if n else None)
    # The full panel has equal weight per deal. Subsets may include only a
    # few opponents per deal, so resample numerator and denominator together.
    if sum(bool(d) for d in deltas.values()) >= 12:
        totals = Counter(r['index'] for r in rows)
        pairs = Counter((d, totals[k]) for k, d in deltas.items())
        weights = np.array(list(pairs.values())) / len(deltas)
        boots = np.random.default_rng(8128).multinomial(len(deltas), weights, 10000)
        net, size = (boots @ np.array(list(pairs))).T
        result['interval95'] = np.quantile(100*net/size, [.025, .975]).round(2).tolist()
    return result


def outcomes(rows):
    return dict(games=len(rows), wins={a: sum(r[a]['winner'] == 'runner' for r in rows) for a in ARMS},
                caps={a: sum('step_cap' in r[a] for r in rows) for a in ARMS},
                **{f'{a}_vs_{b}': paired(rows, a, b) for a, b in PAIRS})


def summarize(rows):
    eligible = [r for r in rows if r['event']]
    events = [r['event'] for r in eligible]
    followed = Counter(e['follow'] for e in events)
    attempted = followed['forced-run'] + followed['sampled-run']
    changed = sum(e['sampled'] != e['install'] or e['follow'] == 'forced-run' for e in events)
    all_games = outcomes(rows)
    different = [dict(index=r['index'], opponent=r['opponent']) for r in rows
                 if len({'step_cap' in r[a] for a in ARMS}) != 1]
    # Even identical totals can conceal differential censoring on distinct deals.
    blocked = bool(different) or max(all_games['caps'].values()) > .005 * len(rows)
    return dict(all=all_games, eligible=outcomes(eligible), ineligible=len(rows)-len(events),
                visible=outcomes([r for r in eligible if r['event']['stratum'] == 'visible']),
                unrezzed=outcomes([r for r in eligible if r['event']['stratum'] == 'unrezzed']),
                follow=dict(followed), fallback=len(events)-attempted,
                changed_attack=sum(e['sampled'] != e['attack'] for e in events),
                changed_install_plan=changed, executed_plan=attempted,
                rates=dict(eligible=len(events)/len(rows), executed=attempted/len(rows), changed=changed/len(rows)),
                differential_caps=different, blocked_by_caps=blocked)


def report(rows, games, aggregate=summarize):
    """Require all eight cells per deal, even if the plan never fires in a cell."""
    expected = {(lane, o, i) for lane in LANES for o in FIELD for i in range(games)}
    lineups, labels = {}, {}
    for row in rows:
        i = row['index']
        key = row['lane'], row['opponent'], i
        if key not in expected:
            raise ValueError('Unexpected or duplicate trial')
        expected.remove(key)
        lineup = _lineup(row, 'dev')
        if lineups.setdefault(i, lineup) != lineup:
            raise ValueError('Unmatched dev deals')
        for name, key, identity in zip(row['schedule'], row['lists'], lineup[:2], strict=True):
            if labels.setdefault(name, (key, identity)) != (key, identity):
                raise ValueError('List changed within the field')
    if expected or not games:
        raise ValueError('Missing trials')
    groups = {}
    for lane in LANES:
        candidates = [r for r in rows if r['lane'] == lane]
        groups[lane] = {name: aggregate([r for r in candidates if r['opponent'] in opponents])
                        for name, opponents in [('transfer', TRANSFER), *((o, (o,)) for o in FIELD)]}
    return dict(deals=games, triples=len(rows), candidate_games=3*len(rows),
                blocked_by_caps=any(s['blocked_by_caps'] for g in groups.values() for s in g.values()),
                lanes=groups)


def batch(config, pool, networks, breakers, lane, opponent, start, size, *, scoring=False):
    from arena import play
    arms, factory, corp, runner = ARMS, Triples, opponent, 'net'
    if scoring:
        import score_plans
        arms, factory, corp, runner = score_plans.ARMS, score_plans.Triples, 'net', opponent
    jobs = [dict(index=i, corp=corp, runner=runner) for i in range(start, start+size) for _ in arms]
    driver = None

    @contextmanager
    def simulator(*params):
        nonlocal driver
        with rollout(*params) as raw:
            driver = factory(raw, jobs, config['seed'], breakers)
            yield driver

    games, paths = play(config, jobs, networks, sample=True, record=False, pool=pool, simulator=simulator)
    if paths:
        raise ValueError('Evaluation may not generate training trajectories')
    return list(results(driver, games, lane, opponent, arms))


def collect(args):
    import torch
    from average import verified, window
    from model import CATALOG, Policy, load, schema
    from train import reference_hash

    if args.out.exists():
        raise FileExistsError(args.out)
    manifest = args.run / 'experiment.json'
    plan = json.loads(manifest.read_bytes())
    fixed = plan['fixed']
    games = args.games or fixed['evaluation']
    parallel = min(games, args.parallel)
    if games % parallel or parallel % args.workers:
        raise ValueError('Use whole batches with equal triples per worker')
    if not fixed['training'] or fixed['training'].lower().startswith('confirm'):
        raise ValueError('Use a development seed')
    runtime = args.runtime or fixed['runtime']['executable']
    scoring = getattr(args, 'scoring', False)
    labels, aggregate = breaker_types, summarize
    extra = ()
    if scoring:
        import score_plans
        labels, aggregate = score_plans.agendas, score_plans.summarize
        extra = ('score_plans.py',)
    paths = {lane: args.run / f'{lane}-{args.end:06d}.pt' for lane in LANES}

    def fingerprint():
        here = Path(__file__).parent
        return dict(experiment=digest(manifest), runtime=runtime_identity(runtime), past=digest(args.past),
                    weights={lane: digest(p) for lane, p in paths.items()},
                    metrics={lane: digest(p.with_suffix('.json')) for lane, p in paths.items()},
                    reference=reference_hash(), scripts={n: digest(here / n) for n in
                    ('plans_field.py', 'plans.py', 'deviation.py', 'average.py', 'scale.py', 'scorecard.py', *extra)})

    frozen = fingerprint()
    if (frozen['past'] != fixed['rival'] or len(set([*frozen['weights'].values(), fixed['rival']])) != 3
            or frozen['runtime']['sha256'] != fixed['runtime']['sha256']):
        raise ValueError('Expected the distinct frozen dev rival and scale runtime')
    os.environ['CUBLAS_WORKSPACE_CONFIG'] = ':4096:8'
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    torch.set_float32_matmul_precision('high')
    spec = schema(2, runtime)
    breakers = labels(spec['cardIds'], {c['id']: c for c in json.loads(CATALOG.read_bytes())})
    past, state = load(args.past, spec, args.device)
    parents = {'past': dict(metadata=state['metadata'], sha256=frozen['past'])}
    del state
    networks = {}
    for lane, path in paths.items():
        step, = window(plan, lane, args.end, 1)
        state, info = verified(path, fixed, step, None)
        cfg = dict(fixed['config'])
        if step.get('route_features'):
            cfg['route_features'] = True
        net = Policy(spec, **cfg)
        if (state['schema'] != spec or state['config'] != cfg or state['catalog_hash'] != net.catalog_hash
                or info['sha256'] != frozen['weights'][lane] or info['metrics_sha256'] != frozen['metrics'][lane]):
            raise ValueError('Changed learner or incompatible full policy')
        net.load_state_dict(state['model'])
        networks[lane] = net.to(args.device)
        parents[lane] = dict(info, metadata=state['metadata'])
        del state

    # The arena uses independent seat RNGs keyed by seed, prefix and deal.
    # All three jobs run concurrently on one worker. No archived outcomes
    # enter the comparison, and there are no scripted-vs-scripted controls.
    prefix = getattr(args, 'deals', None) or fixed['training']+'-development'
    if prefix.lower().startswith('confirm'):
        raise ValueError('Use a development seed')
    config = dict(pool='dev', seed=prefix, workers=args.workers,
                  parallel=3*parallel, runtime=runtime, binary=True, headless=True, manual=False,
                  selective=True, maxSteps=LIMIT, version=2, deterministic=True,
                  temperature=fixed['temperature'])
    data = []
    started = perf_counter()
    with WorkerPool() as pool:
        for opponent in FIELD:
            for lane, net in networks.items():
                pilots = dict(net=net, past=past) if opponent == 'past' else dict(net=net)
                for start in range(0, games, parallel):
                    data.extend(batch(config, pool, pilots, breakers, lane, opponent, start, parallel,
                                      scoring=scoring))
                print(lane, opponent, games, 'triples', round(perf_counter()-started, 1), 's', flush=True)
    if frozen != fingerprint():
        raise ValueError('Evaluation files changed during play')
    summary = report(data, games, aggregate)
    result = dict(config=config, seat='corp' if scoring else 'runner', policy_seed=SEED, sample=True, past_temperature=1., device=args.device,
                  torch=str(torch.__version__), parents=parents, frozen=frozen, end=args.end,
                  seconds=perf_counter()-started, data=data, summary=summary)
    with args.out.open('x', encoding='utf8') as output:
        json.dump(result, output, allow_nan=False)
    return summary


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('run', type=Path)
    p.add_argument('past', type=Path)
    p.add_argument('out', type=Path)
    p.add_argument('--deals', help='Separate seed prefix for new development openings')
    p.add_argument('--scoring', action='store_true', help='Test Corp scoring plans instead of Runner plans')
    p.add_argument('--end', type=positive, default=98304)
    p.add_argument('--games', type=positive, help='Deals per opponent per lane, defaults to the scale panel size')
    p.add_argument('--parallel', type=positive, default=48, help='Triples in one inference batch')
    p.add_argument('--workers', type=positive, default=4)
    p.add_argument('--runtime', help='Default to the scale runtime')
    p.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    summary = collect(p.parse_args())
    print(json.dumps(dict(blocked_by_caps=summary['blocked_by_caps'], lanes={
        lane: {o: dict(s['all'], rates=s['rates']) for o, s in groups.items()}
        for lane, groups in summary['lanes'].items()})))
