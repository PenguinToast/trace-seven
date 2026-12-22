"""E1289. Play an overlooked Scratch peer move, with and without its follow-through.

Use CPU only. Run turn_peer.py GRID FIRST OUTPUT from operator game/.
Six real copies play the same opening. Never condition on unseen cards.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
from random import Random
import shutil
import sys
from time import perf_counter

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from arena import _draws, _sample
from checkpoint_window import regular, require
from model import batch_rows, state_width
import turn_course as game
from turn_exact import Shared
from turn_stakes import engine, save
from wire import words


ARMS = ('a0', 'b0', 'c0', 'a1', 'b1', 'c1')
OFFSETS = ((0,48,96), (16,64,112), (32,80,128))


def config(grid, start, n=game.BATCH):
    require(len(ARMS) == len(game.ARMS), 'Different group width')
    return dict(game.config(grid, start, n), seed='turn-peer-e1289-'+grid)


def actors(grid):
    pair = tuple(Shared(game.load(g)) for g in (grid, 'b' if grid == 'a' else 'a'))
    require(pair[0].spec == pair[1].spec and pair[0].state_width == pair[1].state_width,
            'Different policy schemas')
    return pair


def proposals(own, peer, draw):
    require(len(own) == len(peer) >= 2 and type(draw) is int and 0 <= draw < len(own), 'Bad options')
    order = np.argsort(-np.asarray(own), kind='stable')
    other = int(order[int(order[0] == draw)])
    return [draw, other, int(np.argmax(peer))]


def continuation(arm, root, turn):
    # Called only after the opening. Includes Runner responses on Corp turns.
    return int(arm[1] == '1' and root is not None and root['turn'] <= turn <= root['turn']+1)


class Runner:
    def __init__(self, arm, zero):
        self.arm, self.memory = arm, [zero, zero]
        self.trace = sha256()
        self.offers = []
        self.root = self.end = None
        self.last = self.steps = -1
        self.rows = 0
        self.main = [0, 0]
        self.peer = [0, 0]
        self.first = self.opening = None

    def act(self, frame, scores, samples, uniform):
        t, n = frame['turn'], frame['count']
        require(self.end is None and t >= self.last and frame['steps'] > self.steps and
                frame['branch'] == 'live' and frame['side'] == 'runner' and
                frame['kind'] == 'decision' and all(0 <= k < n for k in samples),
                'Stale game or illegal sample')
        self.last, self.steps = t, frame['steps']
        self.rows += 1
        self.trace.update(frame['row'].encode('ascii'))
        moves = None
        if self.root is None and t >= 3 and frame['root']:
            require(frame['main'] and frame['clicks'] >= 2 and len(frame['kinds']) == n and
                    (not self.offers or t > self.offers[-1]['turn']), 'Wrong opportunity')
            triple = proposals(*scores, samples[0])
            offer = dict(turn=t, steps=self.steps, clicks=frame['clicks'], moves=triple,
                         prefix=self.trace.hexdigest(), kinds=frame['kinds'],
                         own=scores[0].tolist(), peer=scores[1].tolist(), draw=float(uniform))
            self.offers.append(offer)
            if len(set(triple)) == 3:
                self.root, moves = offer, triple
        if moves is not None:
            choice = self.opening = moves['abc'.index(self.arm[0])]
        else:
            follow = continuation(self.arm, self.root, t)
            choice = samples[follow]
            if self.root is not None and t <= self.root['turn']+1:
                j = t-self.root['turn']
                self.main[j] += int(frame['main'] and n > 1)
                self.peer[j] += follow
                if self.first is None and samples[0] != samples[1]:
                    self.first = dict(turn=t, steps=self.steps, prefix=self.trace.hexdigest(),
                                      samples=samples, choice=choice)
        self.trace.update(choice.to_bytes(4, 'little'))
        return choice

    def finish(self, event):
        require(self.end is None and self.steps < event['steps'] <= game.LIMIT and event['branch']=='live',
                'Repeated or early outcome')
        self.end = dict(steps=event['steps'], winner=event.get('winner'), kind=event['kind'],
                        digest=self.trace.hexdigest(), rows=self.rows, main=self.main, peer=self.peer,
                        first=self.first, opening=self.opening)


class Field:
    def __init__(self, pair, schedule):
        self.pair = pair
        zero = torch.zeros(state_width(pair[0]))
        self.copies = [Runner(ARMS[i%6], zero) for i in range(len(schedule['jobs']))]
        self.rng = [Random(json.dumps([schedule['seed'],j['index'],j['corp'],'runner']))
                    for j in schedule['jobs']]

    @torch.inference_mode()
    def respond(self, batch):
        ids = [f['i'] for f in batch]
        require(len(set(ids)) == len(ids) and 0 <= min(ids) <= max(ids) < len(self.copies), 'Invalid batch')
        rows = [words(f['row']) for f in batch]
        counts = [f['count'] for f in batch]
        require(counts == [v[1] for v in rows], 'Different menu')
        x = batch_rows(rows, self.pair[0].device, self.pair[0].spec)
        draws = _draws(ids, self.rng)
        scores, choices = [], []
        for k, model in enumerate(self.pair):
            h = torch.stack([self.copies[i].memory[k] for i in ids])
            logits, _, _, hidden = model(*x, hidden=h, compute_belief=False)
            z = (logits/.6).log_softmax(-1).numpy()
            mask = np.arange(z.shape[1]) < np.asarray(counts)[:, None]
            require(np.isfinite(z[mask]).all() and np.isneginf(z[~mask]).all(), 'Illegal policy output')
            scores.append(z)
            choices.append(_sample(z, ids, self.rng, draws))
            for j, i in enumerate(ids):
                self.copies[i].memory[k] = hidden[j].clone()
        common, answers = {}, []
        for j, (f, i) in enumerate(zip(batch, ids, strict=True)):
            g = self.copies[i]
            z = [v[j,:counts[j]] for v in scores]
            moves = [v[j] for v in choices]
            key = i//6, g.trace.digest()
            observation = (f['row'], f['steps'], f['turn'], f['root'], f['main'],
                           draws[j], tuple(v.tobytes() for v in z))
            require(common.setdefault(key, observation) == observation, 'Changed common menu or predictions')
            answers.append(g.act(f, z, moves, draws[j]))
        return answers


def check(row):
    offers = row['offers']
    last = 2
    root = None
    for item in offers:
        own, peer = (np.array(item[k], dtype=np.float32) for k in ('own','peer'))
        require(root is None and item['turn'] > last and item['clicks'] >= 2 and
                len(item['kinds']) == len(own) and 0 <= item['draw'] < 1 and
                all(np.isfinite(p).all() and abs(np.exp(p).sum()-1) < 1e-5 for p in (own,peer)),
                'Invalid opportunity history')
        last = item['turn']
        sample, = _sample(own[None,:], [0], None, np.array([item['draw']], dtype=np.float32))
        require(item['moves'] == proposals(own, peer, sample), 'Changed proposal')
        if len(set(item['moves'])) == 3:
            root = item
    require(root == row['root'], 'Wrong first disagreement')
    for arm in ARMS:
        out = row[arm]
        require(0 < out['steps'] <= game.LIMIT and 0 <= out['rows'] <= out['steps'] and
                ((out['kind'] == 'terminal' and out['winner'] in ('corp','runner')) or
                 (out['kind'] == 'invalid' and out['steps'] == game.LIMIT and out['winner'] is None)),
                'Invalid outcome')
        require(all(len(out[k]) == 2 and all(type(v) is int and v >= 0 for v in out[k])
                    and sum(out[k]) <= out['rows'] for k in ('main','peer')), 'Invalid follow-up counts')
        require(out['opening'] == (root['moves']['abc'.index(arm[0])] if root else None),
                'Wrong opening action')
        if arm[1] == '0' or root is None:
            require(sum(out['peer']) == 0, 'Peer used in control')
        if root is None:
            require(out == row['a0'] and out['first'] is None and sum(out['main']) == 0,
                    'Changed without a proposal')
    for a in 'abc':
        left, right = row[a+'0'], row[a+'1']
        if left['first'] is None:
            require(all(left[k] == right[k] for k in left if k != 'peer'), 'Changed without a decision')
        else:
            f, g = left['first'], right['first']
            require(root and g and all(f[k] == g[k] for k in f if k != 'choice') and
                    [f['choice'],g['choice']] == f['samples'] and f['choice'] != g['choice'] and
                    root['turn'] <= f['turn'] <= root['turn']+1 and root['steps'] < f['steps'] and
                    right['peer'][f['turn']-root['turn']] > 0, 'Unpaired continuation')


def play(proc, pair, grid, start, n=game.BATCH):
    schedule = config(grid, start, n)
    field = Field(pair, schedule)
    message = schedule
    while True:
        proc.stdin.write(json.dumps(message)+'\n')
        proc.stdin.flush()
        packet = json.loads(proc.stdout.readline())
        for event in packet['results']:
            field.copies[event['i']].finish(event)
        require(packet['done'] == (not packet['batch']), 'Wrong packet')
        if packet['done']:
            break
        message = field.respond(packet['batch'])
    rows = []
    for i in range(0,len(field.copies),6):
        group = field.copies[i:i+6]
        require(all(g.end is not None and g.offers == group[0].offers for g in group),
                'Incomplete games or different proposals')
        job = schedule['jobs'][i]
        row = dict(grid=grid, index=job['index'], corp=job['corp'], offers=group[0].offers,
                   root=group[0].root, **{g.arm:g.end for g in group})
        check(row)
        rows.append(row)
    return rows


def evidence(grid, bun):
    ev = game.evidence(grid, bun)
    require(ev['reference'] == game.REFEREE, 'Different engine')
    for f in ('turn_peer.py','turn_exact.py','model.py','arena.py','wire.py'):
        ev['code'][f] = sha256(regular(HERE/f).read_bytes().replace(b'\r\n',b'\n')).hexdigest()
    return dict(ev, peer=game.RUNNERS['b' if grid == 'a' else 'a'])


def run(grid, first, output):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1289)
    bun = shutil.which('bun')
    before = evidence(grid, bun)
    offsets, = (x for x in OFFSETS if x[0] == first)
    pair = actors(grid)
    output.mkdir()
    files = {}
    with engine(bun, 'turn_course.ts') as proc:
        for start in offsets:
            t = perf_counter()
            rows = play(proc, pair, grid, start)
            elapsed = perf_counter()-t
            name = f'{start}.json'
            files[name] = save(output/name, dict(schedule=config(grid,start), rows=rows, elapsed=elapsed))
            print(grid, start, files[name], round(elapsed,2), pair[0].seen, pair[0].unique, flush=True)
    require(before == evidence(grid, bun) and pair[0].seen == pair[1].seen, 'Changed worker')
    result = dict(evidence=before, files=files, seen=pair[0].seen, unique=[m.unique for m in pair])
    print('Verified', save(output/'result.json', result), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a','b'))
    cli.add_argument('first', type=int, choices=(0,16,32))
    cli.add_argument('output', type=Path)
    run(**vars(cli.parse_args()))
