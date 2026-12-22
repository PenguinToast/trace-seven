"""E1287. Does planning again change which opening move would help?

Freeze Reach A0/B1 and cross the sampled opening and its alternative with
ordinary play, one replan, and a coin on the following round. The first
forecast has no control over live play. Use the E1282 game protocol.
"""
from argparse import ArgumentParser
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
from checkpoint_window import require, regular
from model import batch_rows
import turn_course as game
from turn_exact import Shared
from turn_horizon import TURNS
from turn_replan import Player, audit
from turn_stakes import engine, save
from wire import words

ARMS = ('a0','b0','a1','b1','a2','b2')
OFFSETS = ((0,48,96), (16,64,112), (32,80,128))


def target(grid, index):
    return TURNS[(index+int(grid == 'b')) % 2]


def config(grid, start, n=game.BATCH):
    # The TS engine offers every eligible turn once. Intervene only on
    # the exact designated turn, never a later opportunity after a skip.
    require(len(ARMS) == len(game.ARMS), 'Different lockstep group')
    return dict(game.config(grid, start, n), seed='turn-recourse-e1287-'+grid)


def stage(turn, wanted, roots):
    if turn == wanted:
        require(not roots, 'Repeated initial choice')
        return 0
    if turn == wanted+1 and roots:
        require(len(roots) == 1 and roots[0]['turn'] == wanted, 'Repeated or unpaired replan')
        return 1
    return None


def forced(arm, which, item, coin):
    if which == 0:
        return item['moves'][int(arm[0] == 'b')]
    if arm[1] == '1':
        return game.decision(item)[0]
    return item['moves'][coin if arm[1] == '2' else 0]


def planning(arm, which):
    # One diagnostic copy on the common opening. Only the next-round
    # intervention uses search to make an actual decision.
    return arm == 'a0' if not which else arm[1] == '1'


class Recourse(game.Course):
    def __init__(self, actor, schedule, grid):
        super().__init__(actor, schedule)
        self.grid = grid

    def choose(self, i, item):
        arm = ARMS[i % len(ARMS)]
        which = len(self.roots[i])-1
        bit = game.coin(self.config['seed'], self.config['jobs'][i], item['turn'])
        item['chosen'] = forced(arm, which, item, bit)
        return self.record(i, item['chosen'])

    def offer(self, i, f, scores, move):
        turn = f['turn']
        which = stage(turn, target(self.grid, self.config['jobs'][i]['index']), self.roots[i])
        if which is None:
            return self.record(i, move)
        require(f['main'] and f['clicks'] >= 2 and f['count'] > 1 and
                len(f['kinds']) == f['count'], 'Wrong main menu')
        order = np.argsort(-scores, kind='stable')
        pair = [move, int(order[int(order[0] == move)])]
        item = dict(round=f['round'], turn=turn, clicks=f['clicks'], prefix=self.trace[i].hexdigest(),
                    moves=pair, greedy=int(order[0]), probability=[float(np.exp(scores[a])) for a in pair],
                    kinds=[f['kinds'][a] for a in pair])
        self.roots[i].append(item)
        if planning(ARMS[i % len(ARMS)], which):
            self.pending[i] = item
            return pair
        return self.choose(i, item)

    def evaluate(self, frames):
        # Course.respond batches live and simulated inputs separately.
        # Player.source keeps independent memory and coupled random draws.
        seats = [self.source(f) for f in frames]
        require(len(seats) == len(set(seats)), 'Repeated input stream')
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
            require(rows[j][1] == n and 0 <= move < n and np.isfinite(scores[j,:n]).all()
                    and not np.isfinite(scores[j,n:]).any(), 'Invalid menu')
            self.states[s] = hidden[j].clone()
            self.counts[i][branch] += 1
            if branch == 'live':
                self.trace[i].update(len(rows[j]).to_bytes(4, 'little'))
                self.trace[i].update(rows[j])
                move = self.offer(i, f, scores[j,:n], move) if f['root'] else self.record(i, move)
            elif f['ownTurn']:
                key = (i, r, a, w)
                require(side == 'runner' and f['main'] and key not in self.leaves, 'Invalid landmark')
                if len(self.roots[i]) == 1 and f['ownTurn'] == 1:
                    require(key not in self.earlier, 'Repeated short forecast')
                    self.earlier[key] = float(values[j])
                else:
                    if f['ownTurn'] == 2 and len(self.roots[i]) == 2:
                        # A skipped round is not an extra turn of search.
                        self.leaves[key] = None
                    else:
                        self.leaves[key] = float(values[j])
                    move = None
            answers.append(move)
        return answers

    def finish(self, end):
        Player.finish(self, end)
        i = end['i']
        if end['branch'] == 'live':
            self.ends[i]['counts'] = dict(self.counts[i])
            return
        key = (i, end['round'], end['candidate'], end['world'])
        kind = end['kind']
        self.counts[i][kind] += 1
        if len(self.roots[i]) == 1 and key not in self.earlier:
            self.earlier[key] = self.paths[key] if kind == 'terminal' else None
        for seat in ('corp', 'runner'):
            s = (i, 'sample', *key[1:], seat)
            self.states.pop(s, None)
            self.streams.pop(s, None)

    def pick(self, f):
        i, r = f['i'], f['round']
        item = self.pending.pop(i)
        require(item['round'] == r, 'Wrong pending search')
        def matrix(store):
            return [[store.pop((i, r, a, w)) for w in range(game.WORLDS)] for a in item['moves']]
        item['paths'] = matrix(self.paths)
        if len(self.roots[i]) == 1:
            item['short'] = matrix(self.earlier)
        return self.choose(i, item)


def switches(row):
    if not row['a0']['roots']:
        return False, False
    first = row['a0']['roots'][0]
    return tuple(game.decision(dict(first, paths=first[field]))[0] == first['moves'][1]
                 for field in ('paths','short'))


def check(row):
    grid, index = row['grid'], row['index']
    wanted = target(grid, index)
    require(row['turn'] == wanted and (row['switch'],row['short_switch']) == switches(row),
            'Mislabeled time or forecast')
    bit = game.coin('turn-recourse-e1287-'+grid, row, wanted+1)
    for arm in ARMS:
        outcome = row[arm]
        roots, counts = outcome['roots'], outcome['counts']
        require(len(roots) <= 2 and 0 < outcome['steps'] <= game.LIMIT and
                ((outcome['kind'] == 'terminal' and outcome['winner'] in ('runner','corp')) or
                 (outcome['kind'] == 'invalid' and outcome['winner'] is None
                  and outcome['steps'] == game.LIMIT)), 'Bad outcome')
        searches = 0
        for j, root in enumerate(roots):
            require(root['turn'] == wanted+j and root['clicks'] >= 2 and
                    len(root['moves']) == len(set(root['moves'])) == len(root['kinds']) == 2 and
                    all(type(m) is int and m >= 0 for m in root['moves']) and
                    root['greedy'] in root['moves'] and len(root['probability']) == 2 and
                    all(0 <= v <= 1 for v in root['probability']) and
                    (j == 0 or root['round'] == roots[0]['round']+1), 'Wrong opportunity')
            searched = planning(arm, j)
            require(('paths' in root) == searched and ('short' in root) == (searched and not j) and
                    root['chosen'] == forced(arm, j, root, bit), 'Wrong intervention')
            searches += searched
        require(sum(counts.get(k,0) for k in ('horizon','terminal','invalid')) ==
                2*game.WORLDS*searches, 'Missing search paths')
    for a, b in combinations(ARMS, 2):
        j = audit(row[a], row[b])
        stop = len(row[a]['roots']) if j is None else j+1
        for x, y in zip(row[a]['roots'][:stop], row[b]['roots'][:stop], strict=True):
            require(x['probability'] == y['probability'] and x['greedy'] == y['greedy'],
                    'Different common policy at a shared decision')


def play(proc, actor, grid, start, n=game.BATCH):
    schedule = config(grid, start, n)
    player = Recourse(actor, schedule, grid)
    message = schedule
    while True:
        proc.stdin.write(json.dumps(message, allow_nan=False)+'\n')
        proc.stdin.flush()
        packet = json.loads(proc.stdout.readline())
        for end in packet['results']:
            player.finish(end)
        require(packet['done'] == (not packet['batch']), 'Broken planning packet')
        if packet['done']:
            require(not player.pending and not player.paths and not player.leaves and not player.earlier
                    and len(player.ends) == len(schedule['jobs']), 'Incomplete planning field')
            break
        message = player.respond(packet['batch'])
    rows = []
    for j in range(0, len(schedule['jobs']), len(ARMS)):
        job = schedule['jobs'][j]
        row = dict(grid=grid, index=job['index'], corp=job['corp'], turn=target(grid, job['index']),
                   **{a: player.ends[j+k] for k,a in enumerate(ARMS)})
        row['switch'], row['short_switch'] = switches(row)
        check(row)
        rows.append(row)
    return rows


def evidence(grid, bun):
    base = game.evidence(grid, bun)
    require(base['reference'] == game.REFEREE, 'Changed referee')
    for file in ('turn_recourse.py','turn_exact.py'):
        base['code'][file] = sha256(regular(HERE/file).read_bytes().replace(b'\r\n', b'\n')).hexdigest()
    return base


def run(grid, first, output):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.manual_seed(1287)
    torch.use_deterministic_algorithms(True)
    bun = shutil.which('bun')
    before = evidence(grid, bun)
    offsets, = (g for g in OFFSETS if first == g[0])
    actor = Shared(game.load(grid))
    output.mkdir()
    files = {}
    with engine(bun, 'turn_course.ts') as proc:
        for start in offsets:
            t = perf_counter()
            rows = play(proc, actor, grid, start)
            elapsed = perf_counter()-t
            name = f'{start}.json'
            files[name] = save(output/name, dict(schedule=config(grid, start), rows=rows, elapsed=elapsed))
            print(grid, start, files[name], round(elapsed, 2), actor.seen, actor.unique, flush=True)
    require(evidence(grid, bun) == before, 'Changed worker')
    print('Verified', save(output/'result.json', dict(evidence=before, files=files,
                                                   seen=actor.seen, unique=actor.unique)), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a','b'))
    cli.add_argument('first', type=int, choices=(0,16,32))
    cli.add_argument('output', type=Path)
    run(**vars(cli.parse_args()))
