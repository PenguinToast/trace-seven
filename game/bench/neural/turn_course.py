"""E1282. Compare planning horizons at the first eligible main choice of every Runner turn.

Run from operator game/ with CUDA hidden. Each batch of 16 registrations
contains all six arms and all three opponents in the same forward passes.
No simulated trajectory enters real play. Only the move index comes back.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
from itertools import combinations
import json
import os
from pathlib import Path
import shutil
import sys
from time import perf_counter

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from arena import _sample
from checkpoint_window import regular, require
from controls import reference_hash, runtime_identity
from model import batch_rows
from turn_field import policy
from turn_horizon import FIELD
from turn_recall_score import REFEREE
from turn_replan import Player, audit, rank
from turn_stakes import engine, save
from wire import words


ARMS = ('sample', 'greedy', 'coin', 'next', 'turn', 'two')
BATCH = 16
LIMIT = 3000
WORLDS = 2
PARENT = 'eef5d2e957a5ed86527f64995515da9047e68abf401bafe8f828abac15874808'
RUNNERS = dict(a='5ad54e8d0ade79ee0ffd532ff5140bacdc3c18b88c151031ca66c5496223ba25',
               b='c88fa20ddbaf44e3f025a8784d077cee324ef781289eacc3efd726ca686545e6')
ATTEMPT = Path('.neural/cloud-reach-e1239/attempt-075bff81df194a22a844dd8d3f011253')
TERMINAL = '87e24e0b8799dfb0a37c1ebe71feea0f4d9cd4bc5738fa5d4d74a454a5b59726'


def load(grid):
    raw = regular(ATTEMPT.absolute()/'reach.verified.json').read_bytes()
    require(sha256(raw).hexdigest() == PARENT, 'Changed Reach report')
    i = 'ab'.index(grid)
    row = json.loads(raw)['devices'][i]
    lane = f'lane{i}'
    pin = RUNNERS[grid]
    require(row['job'] == 'reach-'+grid and row['endpoints'][lane] == pin
            and row['training'][lane]['rate'] == 3e-6, 'Changed endpoint')
    root = Path('.neural/reach-field-e1239').absolute()
    final = regular(root/'through-240.json').read_bytes()
    require(sha256(final).hexdigest() == TERMINAL
            and json.loads(final)['panels'][row['job']][lane+'-240']['sha'] == pin, 'Unverified Runner')
    actor = policy(regular(root/'weights'/(pin+'.pt')), pin, 'manual-compact-9-pass')
    require(actor.relation is None and isinstance(actor.history, torch.nn.GRU), 'Wrong policy')
    return actor


def config(grid, start, n=BATCH):
    require(grid in RUNNERS and 0 <= start < start+n <= 144, 'Invalid schedule')
    return dict(seed='turn-course-e1282-'+grid, worlds=WORLDS, limit=LIMIT, together=True,
                jobs=[dict(index=k, corp=opp, turn=1) for k in range(start, start+n)
                      for opp in FIELD for _ in ARMS])


def coin(seed, job, step):
    # Independent of the draw, the sampled worlds, and the forecast.
    key = [seed, job['index'], job['corp'], 'coin', step]
    return sha256(json.dumps(key).encode()).digest()[0] & 1


def endpoint(arm, frame):
    if arm == 'next':
        return frame['next']
    return frame['ownTurn'] == (1 if arm == 'turn' else 2)


class Course(Player):
    def __init__(self, actor, schedule):
        super().__init__(actor, schedule, 'sample')
        self.counts = [Counter() for _ in schedule['jobs']]
        self.earlier = {}

    def offer(self, i, f, scores, move):
        roots = self.roots[i]
        r = f['round']
        require(r == len(roots) < 128 and f['main'] and f['clicks'] >= 2 and f['count'] > 1
                and len(f['kinds']) == f['count'] and (not r or f['turn'] > roots[-1]['turn']),
                'Invalid or repeated turn')
        order = np.argsort(-scores, kind='stable')
        other = int(order[int(order[0] == move)])
        pair = [move, other]
        arm = ARMS[i % len(ARMS)]
        item = dict(round=r, turn=f['turn'], moves=pair, kinds=[f['kinds'][a] for a in pair],
                    clicks=f['clicks'], prefix=self.trace[i].hexdigest(), greedy=int(order[0]),
                    probability=[float(np.exp(scores[a])) for a in pair])
        roots.append(item)
        if arm in ARMS[3:]:
            self.pending[i] = item
            return pair
        if arm == 'greedy':
            move = item['greedy']
        elif arm == 'coin':
            move = pair[coin(self.config['seed'], self.config['jobs'][i], r)]
        item.update(chosen=move, values=None)
        return self.record(i, move)

    @torch.inference_mode()
    def respond(self, frames):
        # Different deal groups advance independently. Never pad live
        # choices against imaginary cards or draw from a shared RNG.
        batches = {'sample': [], 'live': []}
        replies = [None]*len(frames)
        groups = {}
        for k, f in enumerate(frames):
            task = f['kind']
            if task == 'decision':
                task = f['branch']
                batches[task].append(k)
            else:
                require(task == 'pick', 'Unknown request')
                replies[k] = self.pick(f)
            require(groups.setdefault(f['i']//len(ARMS), task) == task, 'Split matched group')
        for indices in batches.values():
            if indices:
                moves = self.evaluate([frames[i] for i in indices])
                for k, move in zip(indices, moves, strict=True):
                    replies[k] = move
        return replies

    def evaluate(self, frames):
        # E1212 keys each stream by job and branch. Its seed excludes arm and
        # candidate. The simulation inherits only the Runner post-root memory.
        seats = [self.source(f) for f in frames]
        require(len(seats) == len(set(seats)), 'Repeated observation')
        rows = [words(f['row']) for f in frames]
        memory = torch.stack([self.states[s] for s in seats])
        data = batch_rows(rows, self.actor.device, self.actor.spec)
        logits, values, _, hidden = self.actor(*data, hidden=memory, compute_belief=False)
        scores = (logits/.6).log_softmax(-1).numpy()
        moves = _sample(scores, seats, self.streams)
        answers = []
        for j, (s, f, move) in enumerate(zip(seats, frames, moves, strict=True)):
            i, branch, r, a, w, side = s
            n = f['count']
            require(n == rows[j][1] and 0 <= move < n and np.isfinite(scores[j, :n]).all()
                    and not np.isfinite(scores[j, n:]).any(), 'Invalid move')
            self.states[s] = hidden[j].clone()
            self.counts[i][branch] += 1
            if branch == 'live':
                self.trace[i].update(len(rows[j]).to_bytes(4, 'little'))
                self.trace[i].update(rows[j])
                move = self.offer(i, f, scores[j, :n], move) if f['root'] else self.record(i, move)
            else:
                arm = ARMS[i % len(ARMS)]
                for h in ARMS[3:ARMS.index(arm)]:
                    if endpoint(h, f):
                        landmark = (i, r, a, w, h)
                        require(side == 'runner' and landmark not in self.earlier, 'Repeated forecast')
                        self.earlier[landmark] = float(values[j])
                if endpoint(arm, f) or f['ownTurn'] == 2:
                    key = (i, r, a, w)
                    require(side == 'runner' and key not in self.leaves, 'Bad forecast')
                    if endpoint(arm, f):
                        self.leaves[key] = float(values[j])
                    else:
                        self.leaves[key] = None
                        self.counts[i]['missing'] += 1
                    move = None
            answers.append(move)
        return answers

    def finish(self, e):
        super().finish(e)
        i = e['i']
        if e['branch'] == 'live':
            self.ends[i]['counts'] = dict(self.counts[i])
        else:
            self.counts[i][e['kind']] += 1
            for h in ARMS[3:i % len(ARMS)]:
                key = (i, e['round'], e['candidate'], e['world'])
                self.earlier.setdefault((*key, h), self.paths[key] if e['kind'] == 'terminal' else None)
            if e['kind'] == 'invalid':
                self.counts[i]['invalid:'+e['reason']] += 1
            for side in ('runner', 'corp'):
                key = (i, 'sample', e['round'], e['candidate'], e['world'], side)
                self.states.pop(key, None)
                self.streams.pop(key, None)

    def pick(self, f):
        i, r = f['i'], f['round']
        item = self.pending.pop(i)
        require(item['round'] == r, 'Wrong root')
        item['paths'] = [[self.paths.pop((i, r, a, w)) for w in range(WORLDS)] for a in item['moves']]
        item['earlier'] = {
            h: [[self.earlier.pop((i, r, a, w, h)) for w in range(WORLDS)] for a in item['moves']]
            for h in ARMS[3:i % len(ARMS)]}
        move, values = decision(item)
        item.update(chosen=move, values=values)
        return self.record(i, move)


def decision(item):
    moves = item['moves']
    paths = {(a, w): score for a, values in zip(moves, item['paths'], strict=True)
             for w, score in enumerate(values)}
    return rank(moves, paths, WORLDS)


def check(row):
    for arm in ARMS:
        out = row[arm]
        roots = out['roots']
        require(0 < out['steps'] <= LIMIT and ((out['kind'] == 'terminal' and out['winner'] in ('corp', 'runner'))
                or (out['kind'] == 'invalid' and out['winner'] is None and out['steps'] == LIMIT)),
                'Unexpected result')
        searches = arm in ARMS[3:]
        counts = out['counts']
        require(sum(counts.get(k, 0) for k in ('horizon', 'invalid', 'terminal'))
                == (len(roots)*2*WORLDS if searches else 0), 'Unaccounted paths')
        last = 0
        for r, item in enumerate(roots):
            require(r == item['round'] and last < item['turn'] and item['clicks'] >= 2
                    and len(set(item['moves'])) == 2 and item['greedy'] in item['moves'], 'Invalid comparison')
            last = item['turn']
            if searches:
                require(decision(item) == (item['chosen'], item['values'])
                        and set(item['earlier']) == set(ARMS[3:ARMS.index(arm)]), 'Changed ranking')
                for paths in item['earlier'].values():
                    decision(dict(moves=item['moves'], paths=paths))
            else:
                target = item['greedy'] if arm == 'greedy' else item['moves'][
                    coin('turn-course-e1282-'+row['grid'], row, r) if arm == 'coin' else 0]
                require(item['chosen'] == target and item['values'] is None and 'paths' not in item, 'Bad control')
    for a, b in combinations(ARMS, 2):
        j = audit(row[a], row[b])
        until = j+1 if j is not None else len(row[a]['roots'])
        for x, y in zip(row[a]['roots'][:until], row[b]['roots'][:until], strict=True):
            require(x['turn'] == y['turn'] and x['greedy'] == y['greedy'], 'Different root before intervention')


def play(proc, actor, grid, start, n=BATCH):
    schedule = config(grid, start, n)
    player = Course(actor, schedule)
    message = schedule
    tick = 0
    while True:
        proc.stdin.write(json.dumps(message, allow_nan=False)+'\n')
        proc.stdin.flush()
        packet = json.loads(proc.stdout.readline())
        for end in packet['results']:
            player.finish(end)
        require(packet['done'] == (not packet['batch']), 'Broken search packet')
        if packet['done']:
            require(not player.pending and not player.paths and not player.leaves and not player.earlier
                    and len(player.ends) == len(schedule['jobs']), 'Incomplete games')
            break
        message = player.respond(packet['batch'])
        tick += 1
        if tick % 1500 == 0:
            print(grid, start, tick, 'ticks', len(player.ends), 'games closed',
                  sum(c['sample'] for c in player.counts), 'simulation rows', flush=True)
    rows = []
    for j in range(0, len(schedule['jobs']), len(ARMS)):
        job = schedule['jobs'][j]
        row = dict(grid=grid, index=job['index'], corp=job['corp'],
                   **{k: player.ends[j+l] for l, k in enumerate(ARMS)})
        check(row)
        rows.append(row)
    return rows


def evidence(grid, bun):
    files = ('turn_course.py', 'offline/turn_course.ts', 'turn_replan.py', 'offline/turn_branch.ts',
             'turn_field.py', 'turn_stakes.py', 'turn_horizon.py')
    return dict(grid=grid, runner=RUNNERS[grid], reach=TERMINAL, runtime=runtime_identity(bun),
                reference=reference_hash(), torch=str(torch.__version__),
                code={k: sha256(regular(HERE/k).read_bytes().replace(b'\r\n', b'\n')).hexdigest() for k in files})


def run(grid, output, offsets):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'Expected CPU only')
    torch.set_num_threads(1)
    torch.manual_seed(1282)
    torch.use_deterministic_algorithms(True)
    bun = shutil.which('bun')
    before = evidence(grid, bun)
    require(before['reference'] == REFEREE and len(set(offsets)) == len(offsets) > 0
            and all(i in range(0, 144, BATCH) for i in offsets), 'Bad reference or assignment')
    actor = load(grid)
    output.mkdir()
    files = {}
    with engine(bun, 'turn_course.ts') as proc:
        for start in offsets:
            t = perf_counter()
            rows = play(proc, actor, grid, start)
            elapsed = perf_counter()-t
            name = f'{start}.json'
            files[name] = save(output/name, dict(schedule=config(grid, start), elapsed=elapsed, rows=rows))
            print(grid, start, files[name], round(elapsed, 2), flush=True)
    require(before == evidence(grid, bun), 'Changed system')
    print('Verified', save(output/'result.json', dict(evidence=before, files=files)), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a','b'))
    cli.add_argument('output', type=Path)
    cli.add_argument('offsets', type=int, nargs='+')
    run(**vars(cli.parse_args()))
