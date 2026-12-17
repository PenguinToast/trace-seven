"""Collect paired single-move alternatives on fresh varied training deals.

Both branches consume the same ordinary policy draw at the intervention.
Only the reply sent to the second simulator changes. The stored features
precede that draw, and neither game is a PPO trajectory. NPZ offsets index
the legal rows of each metadata pair, including empty slices for misses.
"""
import argparse
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import random
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from model import load, schema
from wire import words
from workers import WorkerPool, rollout

SEATS = ('corp', 'runner')


def schedule(count, seed):
    """Cross both seats and lags in each block of four registration indices."""
    if count <= 0 or count % 4:
        raise ValueError('Expected complete blocks of four pairs')
    rng = random.Random(seed + '/schedule')
    turns = {(seat, lag): [] for seat in SEATS for lag in range(2)}
    plans = []
    for start in range(0, count, 4):
        # Index parity is correlated with the order of varied registrations.
        for j, (seat, lag) in enumerate(rng.sample(list(turns), 4)):
            remaining = turns[seat, lag]
            if not remaining:
                # The turn increments at Corp start and continues through Runner end.
                remaining.extend(rng.sample(range(2, 7), 5))
            plans.append(dict(index=start + j, seat=seat, lag=lag, turn=remaining.pop()))
    return plans


def proposal(logits, kinds):
    """Half policy, half uniform kind then uniform legal option of that kind."""
    if len(logits) < 2 or len(logits) != len(kinds) or not np.isfinite(logits).all() or min(kinds) < 1:
        raise ValueError('Invalid legal menu')
    p = np.exp(logits.astype(np.float64) - logits.max())
    counts = np.bincount(kinds)
    return .5 * (p / p.sum() + 1. / (np.count_nonzero(counts) * counts[kinds]))


def eligible(item, plan):
    if item['side'] != plan['seat']:
        return
    row = words(item['row'])
    b, n = map(int, row[:2])
    state = row[4:52]
    if (state[0] != SEATS.index(item['side']) or len(row) != 52 + 33*b + 36*n or b < 1 or n < 1 or
            row[2] != -1 or row[3] or np.any(row[-b:] != -1)):
        raise ValueError('Expected an unlabelled acting seat observation')
    if n > 1 and state[0] == state[1] and state[2] == plan['turn'] and state[3] == 2 and not state[24]:
        return row[52+32*b:-b].reshape(n, 36)[:, 1].copy()


class Twins:
    """Synchronize both seats up to the fork, across fixed cohorts of workers."""

    def __init__(self, driver, plans, seed):
        self.driver, self.remaining = driver, driver.remaining
        self.plans, self.seed = plans, seed
        self.hashes = [hashlib.sha256() for _ in plans]
        self.steps = [0] * len(plans)
        self.events, self.pending = {}, {}
        self.changed = set()
        self.net_rows = 0
        self.targets = []
        self.features = None

    def receive(self, w):
        reply = self.driver.receive(w)
        batch = reply['batch']
        if not batch:
            return reply
        where = {x['i']: j for j, x in enumerate(batch)}
        checks = []
        for j, item in enumerate(batch):
            i = item['i']
            pair = i // 2
            if pair not in self.changed:
                if (i ^ 1) not in where:
                    raise ValueError('Missing twin before intervention')
                if i % 2 == 0:
                    k = where[i + 1]
                    twin = batch[k]
                    if any(item[key] != twin[key] for key in ('pilot', 'side', 'row')):
                        raise ValueError('Different observations before intervention')
                    checks.append((pair, j, k))
                    data = item['row']
                    self.hashes[pair].update(len(data).to_bytes(4, 'little'))
                    self.hashes[pair].update(data)
                    if pair not in self.events and item['pilot'] == 'net':
                        kinds = eligible(item, self.plans[pair])
                        if kinds is not None:
                            self.targets.append((self.net_rows, pair, kinds))
            # arena._decide filters the combined worker batch by pilot in order.
            self.net_rows += item['pilot'] == 'net'
        self.pending[w] = checks
        return reply

    def readout(self, layer, args):
        x, = args
        if self.features is not None or x.ndim != 3 or x.size(0) != self.net_rows or x.size(2) != layer.in_features:
            raise ValueError('Misaligned final policy features')
        self.features = x

    def capture(self, model, args, output):
        """Collect final legal logits after all adjustments, before sampling A."""
        x, self.features = self.features, None
        logits = output[0]
        if x is None or x.shape != (*logits.shape, model.width) or x.size(0) != self.net_rows:
            raise ValueError('Misaligned policy logits')
        if self.targets:
            positions = [i for i, _, _ in self.targets]
            # A single CPU copy for the eligible menus, no retained rollout tensors.
            batch = torch.cat((x[positions], logits[positions, :, None]), dim=2).float().detach().cpu().numpy()
            for menu, (_, pair, kinds) in zip(batch, self.targets, strict=True):
                n = len(kinds)
                if not np.isneginf(menu[n:, -1]).all() or not np.isfinite(menu[:n]).all():
                    raise ValueError('Invalid legal features or padding')
                scores = menu[:n, -1].copy()
                q = proposal(scores, kinds)
                rng = random.Random(self.seed + '/alternate/' + str(self.plans[pair]['index']))
                alternate = rng.choices(range(n), weights=q.tolist())[0]
                event = dict(step=self.steps[pair], alternate=alternate, prefix=self.hashes[pair].hexdigest())
                self.events[pair] = (event, menu[:n, :-1].copy(), scores, kinds)
        self.targets.clear()
        self.net_rows = 0

    def send(self, w, answers):
        if self.net_rows or self.targets:
            raise ValueError('Missing candidate forward pass')
        reply = list(answers)
        for pair, j, k in self.pending.pop(w):
            move = int(answers[j])
            if move != answers[k]:
                raise ValueError('Different sampled actions before intervention')
            if pair in self.events:
                event = self.events[pair][0]
                if 'selected' not in event:
                    event['selected'] = move
                    reply[k] = event['alternate']
                    if reply[k] != move:
                        self.changed.add(pair)
            self.hashes[pair].update(move.to_bytes(4, 'little'))
            self.steps[pair] += 1
        self.driver.send(w, reply)

    def results(self, games, lag_sha256):
        if len(games) != 2 * len(self.plans) or self.pending or self.features is not None or self.net_rows:
            raise ValueError('Incomplete paired rollout')
        for j, plan in enumerate(self.plans):
            a, b = games[2*j:2*j+2]
            if a.get('winner') not in SEATS or b.get('winner') not in SEATS:
                raise ValueError('Cannot label a capped twin')
            if any(a[k] != b[k] for k in ('corp', 'runner', 'lists')):
                raise ValueError('Different twin registrations')
            if j not in self.changed and (a['steps'] != self.steps[j] or
                    any(a.get(k) != b.get(k) for k in ('winner', 'reason', 'steps'))):
                raise ValueError('Unchanged twin diverged')
            event = dict(selected=-1, alternate=-1, step=-1, prefix=self.hashes[j].hexdigest())
            event, features, logits, kinds = self.events.get(j, (event, None, None, None))
            info = dict(**plan, **event, lag_sha256=lag_sha256, corp=a['corp'], runner=a['runner'],
                        collection=a['lists'], winner=a['winner'], alternate_winner=b['winner'],
                        steps=a['steps'], alternate_steps=b['steps'])
            yield info, features, logits, kinds


def paired(config, plans, networks, pool):
    jobs = [dict(index=p['index'], **{s: 'net' if s == p['seat'] else 'past' for s in SEATS})
            for p in plans for _ in range(2)]
    twins = None
    net = networks['net']

    @contextmanager
    def simulator(*params):
        nonlocal twins
        with rollout(*params) as driver:
            twins = Twins(driver, plans, config['seed'])
            with net.policy[-1].register_forward_pre_hook(twins.readout), net.register_forward_hook(twins.capture):
                yield twins

    games, paths = play(config, jobs, networks, sample=True, record=False, pool=pool, simulator=simulator)
    if paths:
        raise ValueError('Unexpected PPO trajectories')
    return twins, games


def arrays(records, metadata):
    records.sort(key=lambda r: r[0]['index'])
    pairs = [r[0] for r in records]
    if [p['index'] for p in pairs] != list(range(len(pairs))):
        raise ValueError('Missing or duplicate deal')
    offsets = np.zeros(len(pairs)+1, dtype=np.int64)
    offsets[1:] = np.cumsum([0 if x is None else len(x) for _, x, _, _ in records])
    features = np.empty((offsets[-1], metadata['width']), np.float32)
    logits = np.empty(offsets[-1], np.float32)
    kinds = np.empty(offsets[-1], np.int16)
    for i, (_, x, y, k) in enumerate(records):
        if x is not None:
            sl = slice(offsets[i], offsets[i+1])
            features[sl], logits[sl], kinds[sl] = x, y, k
    return dict(features=features, logits=logits, kinds=kinds, offsets=offsets,
                metadata=json.dumps(dict(metadata, pairs=pairs), allow_nan=False))


def ancestry(parents):
    base, a, b = parents
    if (type(base['teacher_free']) is not bool or any(
            x['teacher_free'] is not base['teacher_free'] or type(x['games']) is not int or x['games'] <= 0
            for x in parents) or len({x['sha256'] for x in parents}) != 3 or
            a['games'] == b['games'] or max(a['games'], b['games']) >= base['games']):
        raise ValueError('Expected two different earlier opponents from the same lineage')


def collect(args):
    if args.out.exists() or not args.deals or args.deals.lower().startswith('confirm'):
        raise ValueError('Use a new archive and training seed prefix')
    plans = schedule(args.pairs, args.deals)
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(args.seed)
    spec = schema(2, args.runtime)
    nets, parents = [], []
    for path in (args.checkpoint, *args.past):
        net, checkpoint = load(path, spec, args.device)
        meta = checkpoint['metadata']
        nets.append(net)
        parents.append(dict(sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                            teacher_free=meta.get('teacher_free'), games=meta.get('games')))
        del checkpoint
    ancestry(parents)
    config = dict(pool='varied', seed=args.deals, version=2, maxSteps=6000, runtime=args.runtime,
                  binary=True, headless=True, selective=True, deterministic=True,
                  parallel=2 * args.parallel, workers=args.workers)
    metadata = dict(version=1, width=nets[0].width, checkpoint=parents[0], opponents=parents[1:],
                    config=config, seed=args.seed, device=args.device, encoder=spec['encoder'],
                    torch=str(torch.__version__), script=hashlib.sha256(Path(__file__).read_bytes()).hexdigest())
    records = []
    with WorkerPool() as pool:
        for lag, rival in enumerate(nets[1:]):
            subset = [p for p in plans if p['lag'] == lag]
            for start in range(0, len(subset), args.parallel):
                group = subset[start:start+args.parallel]
                # Twin jobs are adjacent and stay in a single worker until the fork.
                workers = max(w for w in range(1, min(args.workers, len(group))+1) if len(group) % w == 0)
                run = dict(config, workers=workers, parallel=2 * len(group))
                twin, games = paired(run, group, dict(net=nets[0], past=rival), pool)
                records.extend(twin.results(games, parents[lag+1]['sha256']))
                print(json.dumps(dict(lag=lag, pairs=len(records), targets=len(twin.events),
                                      switches=len(twin.changed))), flush=True)
    with args.out.open('xb') as output:
        np.savez(output, **arrays(records, metadata))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out', type=Path)
    parser.add_argument('--checkpoint', type=Path, required=True)
    parser.add_argument('--past', nargs=2, type=Path, required=True)
    parser.add_argument('--deals', required=True)
    parser.add_argument('--pairs', type=positive, default=1024)
    parser.add_argument('--parallel', type=positive, default=128, help='Number of simultaneous pairs')
    parser.add_argument('--workers', type=positive, default=4)
    parser.add_argument('--seed', type=int, default=17)
    parser.add_argument('--runtime', default='node')
    parser.add_argument('--device', choices=['cpu', 'cuda'], default='cpu')
    collect(parser.parse_args())
