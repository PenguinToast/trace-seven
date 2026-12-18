"""Dev-only twins. Substitute one projected Run event for a sampled basic HQ/R&D run.

The target is fixed by the ordinary Runner policy. At most one extra answer
can change, on that event's own server menu. Leave costs and all subsequent
play to the frozen pilots. Never return policy trajectories.
"""
import argparse
from collections import Counter
from contextlib import contextmanager
import json
from pathlib import Path
import random
import sys
from time import perf_counter

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from controls import _lineup, runtime_identity
from deviation import Twins
from panel import digest
from plans import main_action, unpack
from plans_field import FIELD, LIMIT, SEED, check_result, paired
from scorecard import TRANSFER
from wire import words
from workers import WorkerPool, rollout

ARMS = ('baseline', 'swap')
CENTRAL = {'hq': 1, 'rd': 2}


def proposal(item, sampled, prints, seed):
    """One draw over legal physical copies, independent of the policies' RNGs."""
    menu = item['eventMenu']
    options = menu['actions']
    if menu['phase'] != 'action' or menu.get('run') or options[sampled]['kind'] != 'run':
        return
    site = options[sampled].get('server')
    if site not in CENTRAL:
        return
    state, board, actions = unpack(words(item['row']))
    if (not main_action(state) or menu['turn'] != state[2] or len(options) != len(actions)
            or actions[sampled, 1] != 3 or actions[sampled, 4] != CENTRAL[site]):
        raise ValueError('Misaligned central run menu')
    candidates = {}
    for j, a in enumerate(options):
        if a['kind'] != 'play' or a['warning'] or site not in a.get('runTargets', ()):
            continue
        card, kind, source = map(int, actions[j, :3])
        if (kind != 4 or not 0 < source <= len(board) or board[source-1, 0] != card
                or card not in prints or prints[card] != a.get('id')
                or actions[j, 18] or source in candidates):
            raise ValueError('Expected one aligned event play per physical copy')
        # Bling can also offer a face-up, held event as though in the grip.
        piece = board[source-1]
        if piece[1] != 6 and not (piece[1] == 17 and piece[26] == -1):
            raise ValueError('Unexpected event source')
        candidates[source] = j
    if not candidates:
        return
    j = random.Random(seed).choice(list(candidates.values()))
    return dict(step=menu['step'], turn=menu['turn'], server=site, sampled=int(sampled), play=j,
                name=options[j]['id'], alternatives=[options[i]['id'] for i in candidates.values()],
                clicks=int(state[14]), credits=int(state[13]), follow='pending')


def follow(event, item, sampled):
    """Ignore intervening payment/trigger choices. Never retry on a later run."""
    menu = item['eventMenu']
    if event['follow'] != 'pending':
        return sampled
    if menu['step'] <= event['step']:
        raise ValueError('Nonchronological event prompt')
    if menu['turn'] != event['turn'] or menu.get('run') or menu['phase'] == 'action':
        event['follow'] = 'no-menu'
        return sampled
    options = menu['actions']
    if not any(a.get('pickPurpose') == 'run' for a in options):
        return sampled
    event['follow'] = 'unmatched-menu'
    if menu.get('focus') != event['name'] or menu['phase'] != 'choice':
        return sampled
    choices = [i for i, a in enumerate(options) if a['kind'] == 'choice' and a.get('pickPurpose') == 'run'
               and a.get('mode') == event['server']]
    if len(choices) != 1 or options[choices[0]]['warning']:
        return sampled
    chosen, = choices
    state, _, actions = unpack(words(item['row']))
    if (len(actions) != len(options) or state[0] != 1 or state[2] != event['turn'] or state[24]
            or actions[chosen, 1] != 44 or actions[chosen, 4] != CENTRAL[event['server']] or actions[chosen, 18]):
        raise ValueError('Misaligned run-server choice')
    event.update(follow='sampled' if sampled == chosen else 'forced', prompt=menu['step'],
                 answer=chosen, original=int(sampled))
    return chosen


class Pairs(Twins):
    def __init__(self, driver, jobs, seed, prints):
        super().__init__(driver, jobs, seed, 'event', None)
        if len(jobs) % 2 or jobs[::2] != jobs[1::2]:
            raise ValueError('Expected duplicate Runner jobs')
        self.prints = prints

    def send(self, w, answers):
        batch = self.pending.pop(w)
        positions = {item['i']: j for j, item in enumerate(batch)}
        reply = list(answers)
        if len(positions) != len(batch) or len(reply) != len(batch):
            raise ValueError('Expected one answer per live game')
        started = set()
        for j, item in enumerate(batch):
            i = item['i']
            root = i - i % 2
            if root in self.events:
                if root not in started and i != root and item['side'] == 'runner':
                    reply[j] = follow(self.events[root], item, answers[j])
                continue
            if (i ^ 1) not in positions:
                raise ValueError('Divergent pre-intervention timing')
            if i != root:
                continue
            k = positions[i+1]
            other = batch[k]
            if (item['side'] != other['side'] or answers[k] != answers[j] or item['row'] != other['row']
                    or item.get('eventMenu') != other.get('eventMenu')):
                raise ValueError('Divergent pre-intervention observation or draw')
            h = self.hashes[root]
            h.update(len(item['row']).to_bytes(4, 'little'))
            h.update(item['row'].encode('ascii'))
            h.update(int(answers[j]).to_bytes(4, 'little'))
            if item['side'] == 'runner':
                seed = f"{self.seed}/{self.jobs[root]['index']}/run-event"
                event = proposal(item, answers[j], self.prints, seed)
                if event:
                    self.events[root] = dict(event, prefix=h.hexdigest())
                    started.add(root)
                    reply[k] = event['play']
        self.driver.send(w, reply)

    def results(self, games, opponent):
        if len(games) != len(self.jobs):
            raise ValueError('Incomplete field')
        for i in range(0, len(games), 2):
            lineup = _lineup(games[i], 'dev')
            event = self.events.get(i)
            arms = {}
            for j, arm in enumerate(ARMS, i):
                game = games[j]
                check_result(game)
                if game['i'] != j or _lineup(game, 'dev') != lineup:
                    raise ValueError('Unmatched twin registration')
                runs = game['runAudit']['runs']
                out = {k: game.get(k) for k in ('winner', 'steps', 'reason')}
                if 'step_cap' in game:
                    out.update(step_cap=game['step_cap'], turns=game['turns'])
                out.update(ledger=runs, points=sum(r['stolenPoints'] for r in runs), runs=len(runs),
                           events=sum(r['kind'] == 'event' for r in runs))
                if event:
                    # Match to the initiating action, including an automatic
                    # server selection. A redirect is not a different start.
                    hits = [r for r in runs if r.get('before', {}).get('step') == event['step']]
                    if len(hits) > 1:
                        raise ValueError('Ambiguous run attribution')
                    out['launch'] = hits[0] if hits else None
                    expected = ('basic', None) if arm == 'baseline' else ('event', event['name'])
                    out['same_target'] = bool(hits and hits[0]['server'] == event['server']
                                              and (hits[0]['kind'], hits[0].get('source')) == expected)
                arms[arm] = out
            if not event and (arms['baseline'] != arms['swap'] or games[i]['runAudit'] != games[i+1]['runAudit']):
                raise ValueError('Unchanged twins diverged')
            if event and event['follow'] == 'pending':
                event['follow'] = 'no-menu'
            yield dict(index=self.jobs[i]['index'], opponent=opponent, corp=lineup[0], runner=lineup[1],
                       lists=lineup[2], schedule=lineup[3], event=event, **arms)


def summarize(rows):
    eligible = [r for r in rows if r['event']]
    matched = [r for r in eligible if all(r[a]['same_target'] for a in ARMS)]
    result = dict(games=len(rows), eligible=len(eligible), matched=len(matched),
                  fallback=len(eligible)-len(matched), targets=dict(Counter(r['event']['server'] for r in eligible)),
                  prints=dict(Counter(r['event']['name'] for r in eligible)),
                  follow=dict(Counter(r['event']['follow'] for r in eligible)),
                  difference=paired(rows, 'swap', 'baseline'), eligible_difference=paired(eligible, 'swap', 'baseline'))
    for arm in ARMS:
        result[arm] = dict(wins=sum(r[arm]['winner'] == 'runner' for r in rows),
                           caps=sum('step_cap' in r[arm] for r in rows),
                           points=sum(r[arm]['points'] for r in rows),
                           launched=sum(r[arm]['same_target'] for r in eligible),
                           matched_accesses=sum(r[arm]['launch']['accesses'] for r in matched),
                           matched_points=sum(r[arm]['launch']['stolenPoints'] for r in matched))
    return result


def report(rows, games):
    expected = {(o, i) for o in FIELD for i in range(games)}
    lineups, labels = {}, {}
    for r in rows:
        key = r['opponent'], r['index']
        lineup = _lineup(r, 'dev')
        if key not in expected or lineups.setdefault(key[1], lineup) != lineup:
            raise ValueError('Duplicate or mismatched development opening')
        expected.remove(key)
        for name, key, identity in zip(r['schedule'], r['lists'], lineup[:2], strict=True):
            if labels.setdefault(name, (key, identity)) != (key, identity):
                raise ValueError('List changed within the field')
    if expected or not rows:
        raise ValueError('Incomplete event field')
    groups = [('medium_guarded', ('medium', 'guarded')), ('transfer', TRANSFER), *((o, (o,)) for o in FIELD)]
    return dict(deals=games, primary='medium_guarded', blocked_by_caps=any('step_cap' in r[a] for r in rows for a in ARMS),
                groups={k: summarize([r for r in rows if r['opponent'] in field]) for k, field in groups})


def batch(config, networks, pool, prints, opponent, start, n):
    from arena import play
    jobs = [dict(index=i, runner='net', corp=opponent) for i in range(start, start+n) for _ in ARMS]
    driver = None

    @contextmanager
    def simulator(*params):
        nonlocal driver
        with rollout(*params) as raw:
            driver = Pairs(raw, jobs, config['seed'], prints)
            yield driver

    games, trajectories = play(config, jobs, networks, sample=True, record=False, pool=pool, simulator=simulator)
    if trajectories:
        raise ValueError('Unexpected training trajectories')
    return list(driver.results(games, opponent))


def collect(args):
    import torch
    from model import CATALOG, load, schema
    from scale import verified_block, window
    from train import reference_hash
    if not args.deals or args.deals.lower().startswith('confirm') or args.out.exists():
        raise ValueError('Use a fresh development output and prefix')
    size = min(args.games, args.parallel)
    if args.games % size or size % args.workers:
        raise ValueError('Require equal batches with whole pairs per worker')
    manifest = args.run / 'experiment.json'
    plan = json.loads(manifest.read_bytes())
    fixed = plan['fixed']
    runtime = fixed['runtime']['executable']
    path = args.run / f'scratch-{args.end:06d}.pt'

    def fingerprint():
        return dict(reference=reference_hash(), runtime=runtime_identity(runtime), experiment=digest(manifest),
                    checkpoint=digest(path), past=digest(args.past), metrics=digest(path.with_suffix('.json')),
                    scripts={n: digest(Path(__file__).with_name(n+'.py')) for n in
                             ('event_probe', 'plans_field', 'plans', 'deviation', 'scorecard', 'scale', 'panel')})

    frozen = fingerprint()
    if (frozen['past'] != fixed['rival'] or frozen['past'] == frozen['checkpoint']
            or frozen['runtime']['sha256'] != fixed['runtime']['sha256'] or fixed['temperature'] != .6):
        raise ValueError('Changed held-out opponent, runtime or temperature')
    torch.set_num_threads(2)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    torch.manual_seed(SEED)
    step, = window(plan, 'scratch', args.end, 1)
    _, info = verified_block(path, fixed, step, None)
    if info['sha256'] != frozen['checkpoint'] or info['metrics_sha256'] != frozen['metrics']:
        raise ValueError('Checkpoint provenance changed')
    spec = schema(2, runtime)
    catalog = {c['id']: c for c in json.loads(CATALOG.read_bytes())}
    prints = {i: name for i, name in enumerate(spec['cardIds'], 1) if catalog[name]['type'] == 'event'}
    net = load(path, spec, 'cpu')[0]
    past = load(args.past, spec, 'cpu')[0]
    config = dict(pool='dev', seed=args.deals, runtime=runtime, workers=args.workers, parallel=2*size,
                  headless=True, version=2, binary=False, eventProbe=True, runAudit=True,
                  manual=False, selective=True, temperature=.6, deterministic=True, maxSteps=LIMIT)
    rows = []
    start = perf_counter()
    with WorkerPool() as pool:
        for opponent in FIELD:
            networks = dict(net=net, past=past) if opponent == 'past' else dict(net=net)
            for i in range(0, args.games, size):
                rows.extend(batch(config, networks, pool, prints, opponent, i, size))
                print(opponent, i+size, 'pairs', round(perf_counter()-start, 2), 's', flush=True)
    if frozen != fingerprint():
        raise ValueError('Changed experiment inputs')
    result = dict(config=config, frozen=frozen, parent=info, policy_seed=SEED, device='cpu',
                  torch=str(torch.__version__), seconds=perf_counter()-start, data=rows, summary=report(rows, args.games))
    with args.out.open('x', encoding='utf8') as f:
        json.dump(result, f, allow_nan=False)
    return result['summary']


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('past', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--end', type=positive, default=245760)
    parser.add_argument('--games', type=positive, default=144)
    parser.add_argument('--workers', type=positive, default=2)
    parser.add_argument('--parallel', type=positive, default=48, help='Pairs per batch')
    parser.add_argument('--deals', default='event-a-dev')
    print(json.dumps(collect(parser.parse_args()), allow_nan=False))
