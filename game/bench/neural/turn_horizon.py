"""E1199. Offline Runner choice horizons on ordinary development deals.

One root per game. Compare a sampled move to its highest-probability
alternative. Select solely from synthetic Runner-view estimates, then
look up what happened in separate real continuations. Missing forecasts
fall back to the sampled move for every horizon. No optimizer or teacher.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
from time import perf_counter

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from arena import _sample
from controls import reference_hash
from dual_report import require
from model import batch_rows, state_width
from plans_field import paired
from turn_field import load
from wire import words


HORIZONS = ('next', 'one', 'two')
ARMS = ('sampled', 'greedy', *HORIZONS)
FIELD = ('medium', 'guarded', 'hard')
TURNS = (3, 6)


def forecasts(root, paths, worlds):
    """All candidates use the same worlds. Earlier horizons freeze at
    their own observation even if the game later ends."""
    moves = root['moves']
    require(len(moves) == len(set(moves)) == 2 and worlds > 0, 'Wrong root')
    require(set(paths) == {(a, w) for a in moves for w in range(worlds)}, 'Incomplete sample matrix')
    if any(p['end']['kind'] == 'invalid' for p in paths.values()):
        return None
    scores = {}
    for name in HORIZONS:
        values = []
        for a in moves:
            leaves = []
            for w in range(worlds):
                p = paths[a, w]
                if name in p:
                    leaf = p[name]['value']
                elif p['end']['kind'] == 'terminal' and p['end']['winner'] in ('corp', 'runner'):
                    leaf = 1. if p['end']['winner'] == 'runner' else -1.
                else:
                    return None
                require(-1 <= leaf <= 1, 'Bad value')
                leaves.append(leaf)
            values.append(sum(leaves)/worlds)
        scores[name] = values
    return scores


def select(root, paths, worlds):
    scores = forecasts(root, paths, worlds)
    a, b = root['moves']
    choices = dict(sampled=a, greedy=root['greedy'])
    for h in HORIZONS:
        choices[h] = b if scores and scores[h][1] > scores[h][0] else a
    return choices, scores


def report(rows):
    def group(items):
        events = [r for r in items if r['root']]
        usable = [r for r in events if r['scores']]
        return dict(games=len(items), roots=len(events), complete=len(usable),
                    invalid=Counter(r['issue'] for r in events if r['issue']),
                    discordant=sum(r['different_outcome'] for r in events),
                    overturned={a: sum(r['choices'][a] != r['choices']['sampled'] for r in events)
                                for a in ARMS},
                    wins={a: sum(r[a]['winner'] == 'runner' for r in items) for a in ARMS},
                    caps={a: sum(r[a]['kind'] != 'terminal' for r in items) for a in ARMS},
                    comparisons={a: paired(items, a, 'sampled') for a in ARMS[1:]},
                    vs_greedy={a: paired(items, a, 'greedy') for a in HORIZONS})
    return {f: group([r for r in rows if r['corp'] in foes])
            for f, foes in [('transfer', FIELD[:2]), *((foe, (foe,)) for foe in FIELD)]}


class Rollout:
    def __init__(self, actor, config):
        self.actor, self.config = actor, config
        self.zero = torch.zeros(state_width(actor))
        self.states, self.streams, self.roots = {}, {}, {}
        self.paths, self.outcomes = {}, {}
        self.rows = Counter()

    def source(self, frame):
        i, b, a, w, seat = (frame[k] for k in ('i', 'branch', 'candidate', 'world', 'side'))
        require(0 <= i < len(self.config['jobs']), 'Unknown game')
        job = self.config['jobs'][i]
        key = (i, b, a, w, seat)
        if key not in self.streams:
            # Common uniforms across moves. Separate draws for the actual
            # continuation and each synthetic world, independent per seat.
            seed = [self.config['seed'], job['index'], job['corp'], job['turn'], b, w, seat]
            self.streams[key] = Random(json.dumps(seed))
            if b == 'live':
                require(i not in self.roots and a == w == -1, 'Late live frame')
            else:
                require(b in ('sample', 'actual') and a in self.roots[i]['moves'], 'Unexpected fork')
            if b != 'live' and seat == 'runner':
                self.states[key] = self.states[i, 'live', -1, -1, 'runner'].clone()
            else:
                require(seat == 'runner' or b == 'sample', 'Private Corp input')
                self.states[key] = self.zero
        return key

    @torch.inference_mode()
    def predict(self, frames):
        seats = [self.source(f) for f in frames]
        require(len(set(seats)) == len(frames), 'Multiple simultaneous actions in a branch')
        compact = [words(f['row']) for f in frames]
        inputs = batch_rows(compact, self.actor.device, self.actor.spec)
        memory = torch.stack([self.states[s] for s in seats])
        logits, values, _, hidden = self.actor(*inputs, hidden=memory, compute_belief=False)
        scores = (logits/.6).log_softmax(-1).numpy()
        sampled = _sample(scores, seats, self.streams)
        answers = []
        for j, f in enumerate(frames):
            i, b, a, w, side = seats[j]
            n = f['count']
            require(f['kind'] == 'decision' and n == compact[j][1] and 0 <= sampled[j] < n
                    and np.isfinite(scores[j, :n]).all() and not np.isfinite(scores[j, n:]).any(),
                    'Malformed menu')
            self.states[seats[j]] = hidden[j].clone()
            self.rows[b] += 1
            move = sampled[j]
            if f['root']:
                job = self.config['jobs'][i]
                if job.get('close'):
                    need = f['needed']
                    require(f['turn'] > job['turn'] and f['main'] and len(need) == 2 and
                            all(type(x) is int for x in need) and min(need) <= 3, 'Not near the score goal')
                else:
                    require(f['turn'] == job['turn'] and 'needed' not in f, 'Wrong fixed round')
                require(b == 'live' and i not in self.roots and n > 1 and len(f['kinds']) == n
                        and side == 'runner', 'Bad root')
                order = np.argsort(-scores[j, :n], kind='stable').tolist()
                moves = [move, next(k for k in order if k != move)]
                self.roots[i] = dict(moves=moves, greedy=order[0], turn=f['turn'], step=f['steps'],
                                     kinds=[f['kinds'][k] for k in moves], count=n,
                                     probs=np.exp(scores[j, moves]).tolist(), value=float(values[j]),
                                     observation=sha256(compact[j]).hexdigest())
                if job.get('close'):
                    self.roots[i]['needed'] = f['needed']
                move = moves
            elif b == 'sample':
                path = self.paths.setdefault((i, a, w), {})
                for name, mark in zip(HORIZONS, (f['next'], f['ownTurn'] == 1, f['ownTurn'] == 2)):
                    if mark:
                        require(side == 'runner' and name not in path, 'Invalid value landmark')
                        path[name] = dict(steps=f['steps'], value=float(values[j]))
                if f['ownTurn'] == 2:
                    move = None
            answers.append(move)
        return answers

    def respond(self, batch):
        # Actual branches cannot influence even the padded tensor dimensions
        # used by the simulated policies or the live prefix.
        require(all(f['branch'] in ('live', 'sample', 'actual') for f in batch), 'Unknown branch')
        replies = [None]*len(batch)
        for branch in ('live', 'sample', 'actual'):
            js = [j for j, f in enumerate(batch) if f['branch'] == branch]
            if js:
                for j, a in zip(js, self.predict([batch[k] for k in js]), strict=True):
                    replies[j] = a
        return replies

    def finish(self, event):
        i, b, a, w = (event[k] for k in ('i', 'branch', 'candidate', 'world'))
        require(0 <= i < len(self.config['jobs']), 'Unknown game')
        if b == 'sample':
            p = self.paths.setdefault((i, a, w), {})
            require('end' not in p and event['kind'] in ('terminal', 'horizon', 'invalid'), 'Bad leaf')
            p['end'] = event
        else:
            require(b in ('live', 'actual') and w == -1 and (i, a) not in self.outcomes
                    and (event['kind'] == 'terminal' or event.get('reason') == 'step-limit'),
                    f'Invalid real outcome {event}')
            self.outcomes[i, a] = dict(event, winner=event.get('winner'))

    def result(self):
        rows = []
        for i, job in enumerate(self.config['jobs']):
            root = self.roots.get(i)
            paths = {(a, w): p for (j, a, w), p in self.paths.items() if j == i}
            choices, scores = (select(root, paths, self.config['worlds']) if root
                               else (dict.fromkeys(ARMS, -1), None))
            # Join the real outcomes only after choosing at every horizon.
            actual = {a: v for (j, a), v in self.outcomes.items() if j == i}
            require(set(actual) == (set(root['moves']) if root else {-1}), 'Missing real continuation')
            issue = None
            if root and not scores:
                issue = next((p['end']['reason'] for p in paths.values()
                              if p['end']['kind'] == 'invalid'), 'missing-landmark')
            rows.append(dict(**job, root=root, paths=list(paths.values()), choices=choices, scores=scores,
                             issue=issue, actual=actual,
                             different_outcome=len({v['winner'] for v in actual.values()}) > 1,
                             **{name: actual[a] for name, a in choices.items()}))
        return rows


def evaluate(proc, actor, config):
    rollout = Rollout(actor, config)
    message = config
    while True:
        proc.stdin.write(json.dumps(message, allow_nan=False)+'\n')
        proc.stdin.flush()
        line = proc.stdout.readline()
        require(line, 'Turn worker failed')
        packet = json.loads(line)
        for event in packet['results']:
            rollout.finish(event)
        require(packet['done'] == (not packet['batch']), 'Malformed final packet')
        if packet['done']:
            return rollout.result(), rollout.rows
        message = rollout.respond(packet['batch'])


def run(grid, folder, games=24, batch=8, worlds=2, tag='pilot'):
    require(0 < batch <= games <= 144 and games % batch == 0 and games % 2 == 0
            and 1 <= worlds <= 16 and tag.isalnum(), 'Invalid development batch')
    torch.manual_seed(1199)
    torch.use_deterministic_algorithms(True)
    actor, _, pins = load(grid)
    runtime = shutil.which('bun')
    require(runtime, 'Bun required')
    seed = f'turn-horizon-e1199-{tag}-{grid}'
    def evidence():
        return dict(seed=seed, games=games, batch=batch, worlds=worlds, pins=pins, torch=str(torch.__version__),
                    reference=reference_hash(), runtime=subprocess.check_output([runtime, '--version'], text=True).strip(),
                    code={f: sha256((HERE/f).read_bytes()).hexdigest() for f in
                          ('turn_horizon.py', 'turn_field.py', 'plans_field.py',
                           'offline/turn_branch.ts', 'offline/turn_rollout.ts')})
    prior = evidence()
    folder.mkdir(exist_ok=False)
    rows, counts = [], Counter()
    started = perf_counter()
    cmd = [runtime, '--no-install', '--no-env-file', 'bench/neural/offline/turn_rollout.ts']
    with subprocess.Popen(cmd, cwd=HERE.parents[1], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding='utf8') as proc:
        try:
            for start in range(0, games, batch):
                jobs = [dict(index=i, turn=TURNS[(i + int(grid == 'b')) % 2], corp=corp)
                        for i in range(start, start+batch) for corp in FIELD]
                chunk, count = evaluate(proc, actor, dict(seed=seed, jobs=jobs, worlds=worlds))
                counts.update(count)
                rows.extend(chunk)
                with (folder/f'{start}.json').open('x') as out:
                    json.dump(chunk, out, allow_nan=False)
                print(len(rows), dict(counts), round(perf_counter()-started, 2), flush=True)
            proc.stdin.close()
            require(proc.wait(timeout=15) == 0, 'Turn worker exited with error')
        finally:
            if proc.poll() is None:
                proc.kill()
    require(evidence() == prior and len(rows) == len(FIELD)*games, 'Incomplete or changed pilot')
    result = dict(evidence=prior, summary=report(rows), rows=counts, elapsed=perf_counter()-started)
    with (folder/'result.json').open('x') as out:
        json.dump(result, out, allow_nan=False, sort_keys=True)
    return result


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('grid', choices=('a', 'b'))
    cli.add_argument('folder', type=Path)
    cli.add_argument('--games', type=int, default=24)
    cli.add_argument('--batch', type=int, default=8)
    cli.add_argument('--worlds', type=int, default=2)
    cli.add_argument('--tag', default='pilot')
    print(json.dumps(run(**vars(cli.parse_args()))['summary'], allow_nan=False))
