"""Dev-only paired test of one Runner installation followed by unrestricted play.

The first eligible hand menu fixes the target before looking at the sampled
move. All subsequent decisions, including optional install costs, remain
with the original policy. Never generate training trajectories.
"""
import argparse
from collections import Counter, defaultdict
from contextlib import contextmanager
import json
from pathlib import Path
import random
import sys
from time import perf_counter


def arguments():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('past', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--source', type=Path, default=Path(__file__).resolve().parent,
                        help='Optional frozen bench/neural dependency directory')
    parser.add_argument('--end', type=int, default=114688)
    parser.add_argument('--games', type=int, default=48, help='Matched deals per opponent and lane')
    parser.add_argument('--workers', type=int, default=3)
    parser.add_argument('--deals', default='investment-a-development')
    return parser.parse_args()


if __name__ == '__main__':
    args = arguments()
    sys.path.insert(0, str(args.source.resolve()))
else:
    sys.path.insert(0, str(Path(__file__).resolve().parent))

from controls import _lineup, runtime_identity
from deviation import Twins
from panel import digest
from plans import main_action, unpack
from plans_field import FIELD, LANES, LIMIT, SEED, check_result, paired
from scorecard import TRANSFER
from wire import words
from workers import WorkerPool, rollout

ARMS = ('baseline', 'install')


def investments(ids, catalog):
    """Printed front text only. Ignore clicks in the effect after the colon."""
    def eligible(card):
        return (card['side'] == 'runner' and card['type'] in ('resource', 'hardware', 'program')
                and any(':' in line and '[click]' in line.partition(':')[0]
                        for line in card['text'].splitlines()))
    return {i: key for i, key in enumerate(ids, 1) if eligible(catalog[key])}


def installed(row):
    return row[1] == 13 or (row[1] == 17 and row[26] == 1)


def target(state, board, actions, designs, seed):
    if not main_action(state) or state[14] < 1 or len(actions) < 2:
        return
    legal = defaultdict(list)
    for i, action in enumerate(actions):
        card, kind, source = map(int, action[:3])
        if kind != 4 or card not in designs or not (1 <= source <= len(board)):
            continue
        face = board[source-1]
        if face[0] == card and face[1] == 6 and not any(installed(p) for p in board[board[:, 0] == card]):
            legal[card].append(i)
    if not legal:
        return
    # One draw per distinct print, then one physical row. Neither opponents
    # nor lanes change the RNG. No policy sampling draws are consumed.
    rng = random.Random(seed)
    card = rng.choice(sorted(legal))
    return dict(card=card, name=designs[card], legal=legal[card], install=rng.choice(legal[card]),
                turn=int(state[2]), clicks=int(state[14]), credits=int(state[13]))


def follow(counts, event, row, move):
    """Count this design, without asserting physical continuity across prompts."""
    state, board, actions = unpack(row)
    card = event['card']
    if not counts['seen'] and any(installed(p) for p in board[board[:, 0] == card]):
        counts['seen'] = 1
    if not main_action(state) or state[14] < 1:
        return
    sources = [i for i, a in enumerate(actions) if a[1] == 8 and a[0] == card
               and 0 < a[2] <= len(board) and board[a[2]-1, 0] == card and installed(board[a[2]-1])]
    counts['menus'] += int(bool(sources))
    counts['uses'] += int(move in sources)


class Pairs(Twins):
    def __init__(self, driver, jobs, seed, designs):
        super().__init__(driver, jobs, seed, 'investment', None)
        self.designs = designs
        if len(jobs) % 2 or jobs[::2] != jobs[1::2]:
            raise ValueError('Expected duplicate jobs')
        self.counts = [Counter() for _ in jobs]

    def send(self, w, answers):
        batch = self.pending.pop(w)
        reply = list(answers)
        positions = {item['i']: j for j, item in enumerate(batch)}
        if len(positions) != len(batch) or len(batch) != len(reply):
            raise ValueError('Expected one decision per live game')
        # Both members are in one worker until the intervention. Compare
        # every seat's full observation bytes and ordinary policy draw.
        for j, item in enumerate(batch):
            i = item['i']
            root = i - i % 2
            event = self.events.get(root)
            if not event or not event['changed']:
                if (i ^ 1) not in positions:
                    raise ValueError('Divergent twin timing')
                other = positions[i ^ 1]
                if (item['side'] != batch[other]['side'] or item['row'] != batch[other]['row']
                        or answers[j] != answers[other]):
                    raise ValueError('Divergent twin observation or draw')
            if event and item['side'] == 'runner':
                follow(self.counts[i], event, words(item['row']), answers[j])
        for j, item in enumerate(batch):
            i = item['i']
            if i % 2 or i in self.events:
                continue
            h = self.hashes[i]
            data = item['row']
            h.update(len(data).to_bytes(4, 'little'))
            h.update(data)
            h.update(int(answers[j]).to_bytes(4, 'little'))
            if item['side'] != 'runner':
                continue
            proposal = target(*unpack(words(data)), self.designs,
                              f"{self.seed}/{self.jobs[i]['index']}/investment")
            if proposal:
                changed = answers[j] not in proposal['legal']
                if changed:
                    reply[positions[i+1]] = proposal['install']
                self.events[i] = dict(proposal, prefix=h.hexdigest(), changed=changed, sampled=int(answers[j]))
        self.driver.send(w, reply)

    def results(self, games, lane, opponent):
        if len(games) != len(self.jobs):
            raise ValueError('Missing game')
        for i in range(0, len(games), 2):
            lineup = _lineup(games[i], 'dev')
            event = self.events.get(i)
            out = {}
            for j, arm in enumerate(ARMS, i):
                game = games[j]
                check_result(game)
                if game['i'] != j or _lineup(game, 'dev') != lineup:
                    raise ValueError('Unmatched twin registration')
                out[arm] = {k: game.get(k) for k in ('winner', 'steps', 'reason', 'step_cap')}
                out[arm].update({key: self.counts[j][key] for key in ('seen', 'menus', 'uses')})
            if not (event and event['changed']) and out['baseline'] != out['install']:
                raise ValueError('Unchanged arms diverged')
            yield dict(index=self.jobs[i]['index'], lane=lane, opponent=opponent, corp=lineup[0],
                       runner=lineup[1], lists=lineup[2], schedule=lineup[3], event=event, **out)


def summarize(rows):
    events = [r['event'] for r in rows if r['event']]
    result = dict(games=len(rows), eligible=len(events), changed=sum(e['changed'] for e in events),
                  targets=dict(Counter(e['name'] for e in events)))
    for arm in ARMS:
        outcomes = [r[arm] for r in rows]
        result[arm] = dict(wins=sum(o['winner'] == 'runner' for o in outcomes),
                           caps=sum(bool(o['step_cap']) for o in outcomes),
                           observed=sum(o['seen'] for o in outcomes),
                           offered=sum(o['menus'] > 0 for o in outcomes),
                           used=sum(o['uses'] > 0 for o in outcomes), uses=sum(o['uses'] for o in outcomes))
    if not any(result[a]['caps'] for a in ARMS):
        result['difference'] = paired(rows, 'install', 'baseline')
    return result


def report(rows, games):
    expected = {(lane, opp, i) for lane in LANES for opp in FIELD for i in range(games)}
    seen = {}
    for row in rows:
        key = row['lane'], row['opponent'], row['index']
        if key not in expected:
            raise ValueError('Unexpected or duplicate game pair')
        expected.remove(key)
        lineup = _lineup(row, 'dev')
        if seen.setdefault(row['index'], lineup) != lineup:
            raise ValueError('Panel registration mismatch')
    if expected or not rows:
        raise ValueError('Incomplete investment field')
    return {lane: {name: summarize([r for r in rows if r['lane'] == lane and r['opponent'] in opponents])
                   for name, opponents in [('transfer', TRANSFER), *((o, (o,)) for o in FIELD)]} for lane in LANES}


def batch(config, network, designs, pool, lane, opponent, count):
    from arena import play
    jobs = [dict(index=i, corp=opponent, runner='net') for i in range(count) for _ in ARMS]
    driver = None

    @contextmanager
    def simulator(*params):
        nonlocal driver
        with rollout(*params) as raw:
            driver = Pairs(raw, jobs, config['seed'], designs)
            yield driver

    games, trajectories = play(config, jobs, network, sample=True, record=False, pool=pool, simulator=simulator)
    if trajectories:
        raise ValueError('Evaluation cannot produce training data')
    return list(driver.results(games, lane, opponent))


def collect(args):
    import torch
    from model import CATALOG, load, schema
    from scale import verified_block, window
    from train import reference_hash
    if not args.deals or args.deals.lower().startswith('confirm') or args.out.exists():
        raise ValueError('Use a development seed and fresh output')
    if args.games < 1 or args.workers < 1 or args.games % args.workers:
        raise ValueError('Use equal whole pairs per worker')
    manifest = args.run / 'experiment.json'
    plan = json.loads(manifest.read_bytes())
    fixed = plan['fixed']
    runtime = fixed['runtime']['executable']
    paths = {lane: args.run / f'{lane}-{args.end:06d}.pt' for lane in LANES}

    def fingerprint():
        return dict(reference=reference_hash(), runtime=runtime_identity(runtime), experiment=digest(manifest),
                    script=digest(Path(__file__)), past=digest(args.past),
                    policies={k: digest(path) for k, path in paths.items()},
                    imports={n: digest(args.source / (n + '.py')) for n in
                             ('scale', 'plans_field', 'plans', 'deviation', 'scorecard', 'panel')})

    frozen = fingerprint()
    if frozen['past'] != fixed['rival'] or frozen['runtime']['sha256'] != fixed['runtime']['sha256']:
        raise ValueError('Mismatched development rival or simulator runtime')
    torch.set_num_threads(2)
    torch.set_num_interop_threads(1)
    torch.set_float32_matmul_precision('high')
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    spec = schema(2, runtime)
    designs = investments(spec['cardIds'], {c['id']: c for c in json.loads(CATALOG.read_bytes())})
    past = load(args.past, spec, 'cpu')[0]
    nets = {}
    for lane, path in paths.items():
        step, = window(plan, lane, args.end, 1)
        _, info = verified_block(path, fixed, step, None)
        if info['sha256'] != frozen['policies'][lane]:
            raise ValueError('Checkpoint changed during loading')
        nets[lane] = load(path, spec, 'cpu')[0]
    config = dict(pool='dev', seed=args.deals, workers=args.workers, parallel=2*args.games,
                  runtime=runtime, binary=True, headless=True, manual=False, selective=True,
                  maxSteps=LIMIT, version=2, deterministic=True, temperature=fixed['temperature'])
    data = []
    start = perf_counter()
    with WorkerPool() as pool:
        for opponent in FIELD:
            for lane, net in nets.items():
                pilots = dict(net=net, past=past) if opponent == 'past' else dict(net=net)
                data.extend(batch(config, pilots, designs, pool, lane, opponent, args.games))
                print(lane, opponent, args.games, 'pairs', round(perf_counter()-start, 2), 's', flush=True)
    if fingerprint() != frozen:
        raise ValueError('Evaluation inputs changed')
    result = dict(config=config, frozen=frozen, end=args.end, policy_seed=SEED, device='cpu',
                  torch=str(torch.__version__), designs=list(designs.values()), seconds=perf_counter()-start,
                  data=data, summary=report(data, args.games))
    with args.out.open('x', encoding='utf8') as f:
        json.dump(result, f, allow_nan=False)
    return result['summary']


if __name__ == '__main__':
    print(json.dumps(collect(args)))
