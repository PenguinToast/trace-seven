"""E1333. Execute the contingent Runner policy picked in sampled worlds.

Use plan_execution.py GRID FIRST OUTPUT from operator game/ on CPU.
The procedure chooses a move and a future *randomization rule*. In
live play the rule only ever sees current legal moves, seat features
and probabilities from the live Runner memory.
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
from checkpoint_window import require, regular
from fork_race import Race, bucket, identities
from model import batch_rows
import turn_course as game
from turn_exact import Shared
from turn_replan import Player
from turn_stakes import engine, save
from wire import words

ARMS = ('sample', 'greedy', 'short', 'first', 'current', 'both')
DEPTH = dict(short=1, first=2, current=2, both=2)
COMMIT = dict(short=1, first=0, current=1, both=2)
ATTEMPT = Path('.neural/cloud-ascent-e1268/attempt-ae94b264b53d441b880c767c16e02c5e')
REPORT = 'b987e56a25ebade41185a202be833116315fc38a333a792297c5e162bd7f8e68'
TERMINAL = '7feda89611540d9831717784d5dd78ca5ec25f358c3ba586e5830ed920ce98e1'
RUNNERS = dict(a='46495bcbb5a34ac44f859b0aeeb275d2e6a90da158c6c472bf1c6c8a36fd25da',
               b='cc73a679df03f6497aa64f2e15dff307605fe0607b100c939716d71c351ecdfa')
LABEL = 'plan-execution-e1333'


def load(grid):
    raw = regular(ATTEMPT.absolute()/'ascent.verified.json').read_bytes()
    require(sha256(raw).hexdigest() == REPORT, 'Changed Ascent report')
    j = 'ab'.index(grid)
    row = json.loads(raw)['devices'][j]
    lane, pin = f'lane{j}', RUNNERS[grid]
    require(row['job'] == 'ascent-'+grid and row['endpoints'][lane] == pin
            and row['training'][lane]['rate'] == 3e-6, 'Wrong parent')
    root = Path('.neural/ascent-field-e1268').absolute()
    final = regular(root/'through-240.json').read_bytes()
    require(sha256(final).hexdigest() == TERMINAL
            and json.loads(final)['panels'][row['job']][lane+'-240']['sha'] == pin, 'Wrong Runner')
    return Shared(game.policy(regular(root/'weights'/(pin+'.pt')), pin, 'manual-compact-9-pass'))


def config(grid, start, n=game.BATCH, *, pilot=False):
    require(len(ARMS) == len(game.ARMS), 'Different group size')
    return dict(game.config(grid, start, n), seed=LABEL+('-pilot-' if pilot else '-')+grid)


def expires(age, depth, main):
    # The public turn advances at Corp start. The plan can still respond
    # to that Corp before the Runner's next action phase begins.
    require(age >= 0 and depth in (1, 2), 'Invalid clock')
    return age > depth or (age == depth and main)


def seed(grid, index, turn, role, option, pilot):
    # A plan is independent of the real deal seed, rival and world index.
    return f'E1333/{int(pilot)}/{grid}/{index}/{turn}/{role}/{option}'


def selection(arm, item):
    if arm not in DEPTH:
        return (item['greedy'] if arm == 'greedy' else item['moves'][0]), 0
    move, values = game.decision(item)
    return move, (COMMIT[arm] if values is not None else 0)


def address(race, row):
    context = bucket(row[4:52])
    return context, race.visits[context]


def labels(row):
    n, m = map(int, row[:2])
    return list(identities(row[52+32*n:-n].reshape(m, 36)))


def agreement(imagined, real):
    # Scored after play. Compare visible move identities, not menu offsets.
    # Each of the two sampled worlds counts once per live voluntary move.
    counts = [[0]*4 for _ in range(2)]
    for k, key, chosen, base in real:
        for path in imagined:
            counts[k][0] += 1
            if key in path:
                counts[k][1] += 1
                counts[k][2] += int(path[key] == chosen)
                counts[k][3] += int(path[key] == base)
    return counts


class Execution(game.Course):
    def __init__(self, actor, schedule, grid, pilot):
        super().__init__(actor, schedule)
        self.grid, self.pilot = grid, pilot
        self.current = {}
        self.simulated_actions = {}
        self.real_actions = {}
        self.audit = [[] for _ in schedule['jobs']]
        self.base = [self.race(i, 0, 'live', 0) for i in range(len(self.roots))]

    def race(self, i, turn, role, option):
        index = self.config['jobs'][i]['index']
        return Race(seed(self.grid, index, turn, role, option, self.pilot))

    def record_move(self, i, move, role):
        self.audit[i].append((self.trace[i].digest(), move, role))
        return self.record(i, move)

    def activate(self, i, item):
        move, duration = selection(ARMS[i % len(ARMS)], item)
        item.update(chosen=move, duration=duration, follow=[0, 0], changed=[0, 0])
        if duration:
            self.current[i] = self.race(i, item['turn'], 'plan', item['moves'].index(move))
            self.real_actions[i, item['round']] = []
        return self.record_move(i, move, 'opening')

    def live(self, i, f, row, scores):
        self.trace[i].update(len(row).to_bytes(4, 'little'))
        self.trace[i].update(row)
        sample = self.base[i].choose({'row': row}, scores) if len(scores) > 1 else 0
        turn = f['turn']
        prior = self.roots[i][-1] if self.roots[i] else None
        if i in self.current:
            age = turn-prior['turn']
            if expires(age, prior['duration'], f['main']):
                del self.current[i]
            else:
                k = int(age > 1 or (age == 1 and (f['main'] or prior.get('second', False))))
                if k:
                    prior['second'] = True
                if len(scores) == 1:
                    return self.record_move(i, 0, 'forced')
                key = address(self.current[i], row)
                selected = self.current[i].choose({'row': row}, scores)
                moves = labels(row)
                self.real_actions[i, prior['round']].append((k, key, moves[selected], moves[sample]))
                prior['follow'][k] += 1
                prior['changed'][k] += int(selected != sample)
                return self.record_move(i, selected, 'next' if k else 'same')
        # Every arm uses the same two-round eligibility rule, even if
        # its policy does not execute any of the proposed continuation.
        if not f['root'] or (prior and turn < prior['turn']+2):
            return self.record_move(i, sample, 'ordinary')
        require(f['main'] and f['clicks'] >= 2 and len(scores) == len(f['kinds']) > 1, 'Wrong menu')
        order = np.argsort(-scores, kind='stable')
        pair = [sample, int(order[int(order[0] == sample)])]
        item = dict(turn=turn, round=f['round'], clicks=f['clicks'], prefix=self.trace[i].hexdigest(),
                    moves=pair, greedy=int(order[0]), kinds=[f['kinds'][x] for x in pair],
                    probability=[float(np.exp(scores[x])) for x in pair])
        self.roots[i].append(item)
        if ARMS[i % len(ARMS)] in DEPTH:
            self.pending[i] = item
            return pair
        return self.activate(i, item)

    def simulated(self, s, f, row, scores, value):
        i, _, r, a, w, side = s
        depth = DEPTH[ARMS[i % len(ARMS)]]
        item = self.pending[i]
        if f['ownTurn'] >= depth:
            key = (i, r, a, w)
            require(side == 'runner' and f['main'] and key not in self.leaves, 'Invalid leaf')
            self.leaves[key] = float(value) if f['ownTurn'] == depth else None
            return None
        if len(scores) == 1:
            return 0
        if not isinstance(self.streams[s], Race):
            # Same Runner rule across worlds. Same Corp rule across
            # proposals within one world. Each maintains its own visits.
            role, slot = ('plan', item['moves'].index(a)) if side == 'runner' else ('reply', w)
            self.streams[s] = self.race(i, item['turn'], role, slot)
        rng = self.streams[s]
        key = address(rng, row)
        selected = rng.choose({'row': row}, scores)
        if side == 'runner':
            path = self.simulated_actions.setdefault((i, r, a, w), {})
            require(key not in path, 'Duplicate random address')
            path[key] = labels(row)[selected]
        return selected

    def evaluate(self, frames):
        seats = [self.source(f) for f in frames]
        require(len(seats) == len(set(seats)), 'Repeated input')
        rows = [words(f['row']) for f in frames]
        data = batch_rows(rows, self.actor.device, self.actor.spec)
        memory = torch.stack([self.states[s] for s in seats])
        logits, values, _, hidden = self.actor(*data, hidden=memory, compute_belief=False)
        scores = (logits/.6).log_softmax(-1).numpy()
        replies = []
        for j, (s, f, row) in enumerate(zip(seats, frames, rows, strict=True)):
            i, branch = s[:2]
            n = f['count']
            require(n == row[1] and n > 0 and np.isfinite(scores[j, :n]).all()
                    and not np.isfinite(scores[j, n:]).any(), 'Invalid legal distribution')
            self.states[s] = hidden[j].clone()
            self.counts[i][branch] += 1
            if branch == 'live':
                move = self.live(i, f, row, scores[j, :n])
            else:
                move = self.simulated(s, f, row, scores[j, :n], values[j])
            replies.append(move)
        return replies

    def finish(self, end):
        Player.finish(self, end)
        i = end['i']
        if end['branch'] == 'live':
            self.ends[i]['counts'] = dict(self.counts[i])
            for root in self.roots[i]:
                r = root['round']
                if root['duration']:
                    paths = [self.simulated_actions.get((i, r, root['chosen'], w), {})
                             for w in range(game.WORLDS)]
                    root['agreement'] = agreement(paths, self.real_actions.pop((i, r)))
                for a in root['moves']:
                    for w in range(game.WORLDS):
                        self.simulated_actions.pop((i, r, a, w), None)
        else:
            self.counts[i][end['kind']] += 1
            for side in ('runner', 'corp'):
                key = (i, 'sample', end['round'], end['candidate'], end['world'], side)
                self.states.pop(key, None)
                self.streams.pop(key, None)

    def pick(self, f):
        i, r = f['i'], f['round']
        item = self.pending.pop(i)
        require(item['round'] == r, 'Wrong comparison')
        item['paths'] = [[self.paths.pop((i, r, a, w)) for w in range(game.WORLDS)] for a in item['moves']]
        return self.activate(i, item)


def divergence(left, right, a, b):
    for j, (x, y) in enumerate(zip(left, right)):
        require(x[0] == y[0], 'Different observation before first action change')
        if x[1] != y[1]:
            require(x[2] not in ('ordinary', 'forced') or y[2] not in ('ordinary', 'forced'),
                    'Mismatch outside intervention')
            return [j, x[2], y[2]]
    require(len(left) == len(right) and all(a[k] == b[k] for k in ('digest', 'steps', 'winner', 'kind')),
            'Different results with identical choices')
    return None


def check(row):
    for arm in ARMS:
        out = row[arm]
        counts = out['counts']
        require(0 < out['steps'] <= game.LIMIT and
                (out['kind'] == 'terminal' and out['winner'] in ('corp', 'runner') or
                 out['kind'] == 'invalid' and out['winner'] is None and out['steps'] == game.LIMIT),
                'Missing outcome')
        roots = out['roots']
        require(sum(counts.get(k, 0) for k in ('horizon', 'terminal', 'invalid'))
                == (2*game.WORLDS*len(roots) if arm in DEPTH else 0), 'Missing continuation')
        last = -1
        for item in roots:
            require(item['turn'] >= last+2 and item['clicks'] >= 2 and len(set(item['moves'])) == 2
                    and item['greedy'] in item['moves'] and ('paths' in item) == (arm in DEPTH)
                    and (item['chosen'], item['duration']) == selection(arm, item)
                    and all(0 <= c <= n and (j < item['duration'] or not n)
                            for j, (c,n) in enumerate(zip(item['changed'], item['follow'], strict=True))),
                    'Invalid plan or overlapping windows')
            if item['duration']:
                require(len(item['agreement']) == 2 and all(
                    game.WORLDS*n == total >= shared >= max(selected, base) and min(selected, base) >= 0
                    for n, (total, shared, selected, base) in zip(item['follow'], item['agreement'], strict=True)),
                    'Missing comparison with sampled paths')
            last = item['turn']
    for a, b in combinations(ARMS, 2):
        d = row['first_change'][a+'-'+b]
        if d is None:
            require(all(row[a][k] == row[b][k] for k in ('digest','steps','winner','kind')),
                    'Changed undiverged game')
        if a in ('first','current') and b in ('current','both') and d:
            require(d[1] == 'ordinary' and d[2] in (('next',) if a == 'current' else ('same','next')),
                    'First divergence outside the planned continuation')
        for x, y in zip(row[a]['roots'], row[b]['roots']):
            if x['prefix'] != y['prefix']:
                break
            require(all(x[k] == y[k] for k in ('turn','round','clicks','moves','greedy','kinds','probability')),
                    'Different common proposal')
            if a in DEPTH and b in DEPTH and DEPTH[a] == DEPTH[b]:
                require(x['paths'] == y['paths'], 'Different common forecasts')


def play(proc, actor, grid, start, n=game.BATCH, *, pilot=False):
    schedule = config(grid, start, n, pilot=pilot)
    player = Execution(actor, schedule, grid, pilot)
    message = schedule
    while True:
        proc.stdin.write(json.dumps(message, allow_nan=False)+'\n')
        proc.stdin.flush()
        packet = json.loads(proc.stdout.readline())
        for end in packet['results']:
            player.finish(end)
        require(packet['done'] == (not packet['batch']), 'Invalid packet')
        if packet['done']:
            require(not player.paths and not player.leaves and not player.pending
                    and not player.simulated_actions and not player.real_actions
                    and len(player.ends) == len(schedule['jobs']), 'Incomplete field')
            break
        message = player.respond(packet['batch'])
    rows = []
    for j in range(0, len(player.ends), len(ARMS)):
        job = schedule['jobs'][j]
        group = {arm: player.ends[j+k] for k, arm in enumerate(ARMS)}
        audit = dict(zip(ARMS, player.audit[j:j+len(ARMS)], strict=True))
        delta = {a+'-'+b: divergence(audit[a], audit[b], group[a], group[b])
                 for a, b in combinations(ARMS, 2)}
        row = dict(grid=grid, index=job['index'], corp=job['corp'], first_change=delta, **group)
        check(row)
        rows.append(row)
    return rows


def evidence(grid, bun):
    info = game.evidence(grid, bun)
    info.pop('reach')
    info.update(ascent=TERMINAL, report=REPORT, runner=RUNNERS[grid])
    for file in ('plan_execution.py', 'fork_race.py', 'turn_exact.py'):
        info['code'][file] = sha256(regular(HERE/file).read_bytes().replace(b'\r\n', b'\n')).hexdigest()
    require(info['reference'] == game.REFEREE, 'Wrong policy or engine')
    return info


def run(grid, first, output, *, pilot=False, resume=()):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.manual_seed(1333)
    torch.use_deterministic_algorithms(True)
    bun = shutil.which('bun')
    before = evidence(grid, bun)
    actor = load(grid)
    if not pilot and not resume:
        output.mkdir()
    require(not resume or (not pilot and len(resume) < 3 and output.resolve(strict=True) == output.absolute()
                           and not os.path.lexists(output/'result.json')), 'Unexpected resume')
    files = {}
    with engine(bun, 'turn_course.ts') as proc:
        for start in ([first] if pilot else range(first, 144, 48)):
            name = f'{start}.json'
            if len(files) < len(resume):
                raw = regular(output/name).read_bytes()
                pin = sha256(raw).hexdigest()
                require(pin == resume[len(files)], 'Changed completed batch')
                batch = json.loads(raw)
                require(batch['evidence'] == before and batch['schedule'] == config(grid, start),
                        'Changed resume inputs')
                for row in batch['rows']:
                    check(row)
                actor.seen, actor.unique = batch['seen'], batch['unique']
                files[name] = pin
                continue
            t = perf_counter()
            n = 1 if pilot else game.BATCH
            rows = play(proc, actor, grid, start, n, pilot=pilot)
            elapsed = perf_counter()-t
            if pilot:
                print('pilot', len(rows), actor.seen, actor.unique, round(elapsed, 2),
                      [row['first_change']['current-both'] for row in rows])
                return
            batch = dict(schedule=config(grid, start), rows=rows, elapsed=elapsed,
                         seen=actor.seen, unique=actor.unique, evidence=before)
            files[name] = save(output/name, batch)
            print(grid, start, files[name], round(elapsed, 2), actor.seen, actor.unique, flush=True)
    require(before == evidence(grid, bun), 'Changed environment')
    print('Verified', save(output/'result.json', dict(evidence=before, files=files,
                                                       seen=actor.seen, unique=actor.unique)), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a','b'))
    cli.add_argument('first', type=int, choices=(0,16,32))
    cli.add_argument('output', type=Path)
    cli.add_argument('--resume', nargs='+', default=())
    run(**vars(cli.parse_args()))
