"""E1226. Change the age of the Runner policy at observed turn boundaries.

Every development game has six real copies. Both recurrent networks see
the same seat-visible history of that copy, including what was actually
played. Neither gets the other policy's suggestions or private state.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
import os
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
from arena import _draws, _sample
from controls import reference_hash
from model import batch_rows, state_width
from span_window import _bind
from turn_factor import locked
from turn_field import policy
from turn_follow import FIELD, WORKER, evaluate, regular, require
from turn_returns import read
from turn_scale import START
from wire import words


SUSTAIN = '679cc11f31e2f1926e079d8d02ccdf0cf5b06afb930e4817d52a3e01cbb92ef6'
ARMS = ('early', 'late', 'opening', 'rest', 'odd', 'even')
ORIGINS = ('a0', 'a1', 'b0', 'b1')
SHARDS = 4
WIDTH = 4
LIMIT = 24000


def identity(directory, origin):
    require(origin in ORIGINS, 'Unexpected policy')
    grid, lane = origin
    before = read(directory/'sustain-field-e1148/through-240.json', SUSTAIN)
    after = read(directory/'grow-field-e1201/through-0.json', START)
    # The E1201 strength panels use their own frozen referee. Only the
    # policy pins come from them. Run every arm on the E1202 referee.
    _, planning = locked(directory, grid)
    require(before['reference'] == after['reference'] and planning['reference'] == reference_hash(),
            'Changed game')
    table = before['panels']['sustain-'+grid]
    pins = [table[f'lane{lane}-{age}']['sha'] for age in (0, 240)]
    require(pins[0] != pins[1] and pins[1] == after['panels']['grow-'+grid][f'lane{lane}-0']['sha'],
            'Wrong lineage')
    code = {f: sha256(regular(HERE/f).read_bytes()).hexdigest() for f in
            ('turn_switch.py', 'turn_field.py', 'turn_horizon.py', WORKER)}
    runtime = subprocess.check_output([shutil.which('bun'), '--version'], text=True).strip()
    require(planning['runtime'] == runtime and planning['torch'] == str(torch.__version__),
            'Changed runtime')
    return dict(seed='switch-e1226-'+grid, origin=origin, pins=pins, reference=planning['reference'],
                runtime=runtime, torch=str(torch.__version__), code=code)


def models(directory, spec):
    actors = [policy(directory/'sustain-field-e1148/weights'/(pin+'.pt'), pin,
                     'manual-compact-9-pass') for pin in spec['pins']]
    require(actors[0].spec == actors[1].spec, 'Changed input schema')
    return actors


def jobs(seed, start, width=WIDTH):
    return dict(seed=seed, limit=LIMIT, worlds=0, jobs=[
        dict(index=i, corp=f, arm=arm, turn=3)
        for i in range(start, start+width) for f in FIELD for arm in ARMS])


def later(arm, opening, turn):
    if arm == 'opening':
        return opening
    if arm == 'rest':
        return not opening
    if arm in ('odd', 'even'):
        return turn % 2 == int(arm == 'odd')
    require(arm in ('early', 'late'), 'Unknown assignment')
    return arm == 'late'


class Game:
    def __init__(self, job, zero):
        self.job = job
        self.memory = [zero, zero]
        self.turn, self.step, self.opened = -1, -1, False
        self.trace = sha256()
        self.tally = Counter()
        self.end = None

    def phase(self, frame):
        t = frame['turn']
        require(frame['side'] == 'runner' and frame['branch'] in ('live','actual')
                and frame['world'] == -1 and frame['kind'] == 'decision' and self.end is None
                and t >= self.turn and frame['steps'] > self.step and frame['count'] > 0,
                'Unexpected observation')
        if t > self.turn:
            self.opened = False
        self.turn, self.step = t, frame['steps']
        if frame['count'] == 1:
            return 'forced'
        if not frame['main']:
            return 'other'
        if self.opened:
            return 'later'
        self.opened = True
        return 'first'

    def act(self, frame, moves, tv):
        phase = self.phase(frame)
        require(all(0 <= m < frame['count'] for m in moves), 'Invalid move')
        use = later(self.job['arm'], phase == 'first', self.turn)
        choice = moves[int(use)]
        self.tally[phase] += 1
        self.tally[phase+'_tv'] += tv
        self.tally[phase+'_different'] += int(moves[0] != moves[1])
        self.tally['late_rows'] += int(use)
        self.trace.update(frame['row'].encode())
        self.trace.update(choice.to_bytes(4, 'little'))
        return choice

    def result(self):
        require(self.end is not None, 'Missing outcome')
        return dict(**self.job, trace=self.trace.hexdigest(), tally=dict(self.tally), **self.end)


class Switch:
    def __init__(self, actors, config):
        self.actors = actors
        self.rows = Counter()
        zero = torch.zeros(state_width(actors[0]))
        self.games = [Game(j, zero) for j in config['jobs']]
        # Separate states of the random generator, common uniforms across
        # the six assignments, the rivals and the two lanes on one grid.
        self.rng = [Random(json.dumps(['switch-draw', config['seed'][-1], j['index']]))
                    for j in config['jobs']]

    @torch.inference_mode()
    def respond(self, batch):
        ids = [f['i'] for f in batch]
        require(len(set(ids)) == len(ids) and min(ids) >= 0 and max(ids) < len(self.games), 'Bad ids')
        compact = [words(f['row']) for f in batch]
        counts = [f['count'] for f in batch]
        require(counts == [x[1] for x in compact], 'Wrong menu size')
        x = batch_rows(compact, self.actors[0].device, self.actors[0].spec)
        uniforms = _draws(ids, self.rng)
        choices, probs = [], []
        for k, actor in enumerate(self.actors):
            h = torch.stack([self.games[i].memory[k] for i in ids])
            logits, _, _, hidden = actor(*x, hidden=h, compute_belief=False)
            scores = (logits/.6).log_softmax(-1).numpy()
            legal = np.arange(scores.shape[1]) < np.asarray(counts)[:, None]
            require(np.array_equal(legal, np.isfinite(scores)), 'Invalid masked probabilities')
            probs.append(np.exp(scores))
            choices.append(_sample(scores, ids, self.rng, uniforms))
            for j, i in enumerate(ids):
                self.games[i].memory[k] = hidden[j].clone()
        tv = .5*np.abs(probs[0]-probs[1]).sum(axis=1)
        common, answers = {}, []
        for j, i in enumerate(ids):
            g = self.games[i]
            f = batch[j]
            pair = tuple(a[j] for a in choices)
            # Before a fork, identical histories must still give identical
            # observations and proposals regardless of the assignment.
            key = (i//len(ARMS), g.trace.digest())
            observed = (f['row'], f['steps'], f['turn'], f['main'], pair)
            require(common.setdefault(key, observed) == observed, 'Changed common prefix')
            answers.append(g.act(f, pair, float(tv[j])))
        self.rows['runner'] += len(batch)
        return answers

    def finish(self, event):
        require(event['kind'] == 'terminal' and event['winner'] in ('corp','runner')
                and event['branch'] in ('live','actual') and event['world'] == -1
                and 0 <= event['i'] < len(self.games), 'Unresolved or invalid result')
        game = self.games[event['i']]
        require(game.end is None and game.step < event['steps'] <= LIMIT, 'Duplicate or stale result')
        game.end = dict(steps=event['steps'], winner=event['winner'])

    def result(self):
        return [g.result() for g in self.games]


play = _bind(evaluate, Rollout=Switch)

def validate(rows, cfg):
    total, outcomes = 0, {}
    for i, (r, job) in enumerate(zip(rows, cfg['jobs'], strict=True)):
        require({k:r[k] for k in job} == job and 0 < r['steps'] <= LIMIT and r['winner'] in ('corp','runner')
                and len(bytes.fromhex(r['trace'])) == 32, 'Unexpected result')
        counts = Counter(r['tally'])
        n = 0
        for name in ('forced','first','later','other'):
            require(0 <= counts[name+'_different'] <= counts[name]
                    and 0 <= counts[name+'_tv'] <= counts[name]+1e-4, 'Invalid disagreement')
            n += counts[name]
        require(0 <= counts['late_rows'] <= n <= r['steps'], 'Incorrect actor count')
        target = dict(early=0, late=n, opening=counts['first'], rest=n-counts['first'])
        require(counts['late_rows'] == target.get(job['arm'], counts['late_rows']), 'Wrong assignment')
        key = (i//len(ARMS), r['trace'])
        end = (r['steps'], r['winner'])
        require(outcomes.setdefault(key, end) == end, 'Contradictory outcomes on identical play')
        total += n
    return total


def offsets(shard):
    require(0 <= shard < SHARDS and 144 % (WIDTH*SHARDS) == 0, 'Bad shard')
    return range(shard*WIDTH, 144, WIDTH*SHARDS)


def run(directory, origin, shard):
    require(os.getenv('CUDA_VISIBLE_DEVICES') == '-1' and torch.get_num_threads() == 1, 'CPU only')
    torch.manual_seed(1226)
    torch.use_deterministic_algorithms(True)
    spec = identity(directory, origin)
    actors = models(directory, spec)
    folder = directory/f'turn-switch-e1226-{origin}-{shard}'
    folder.mkdir(exist_ok=False)
    files, total = {}, 0
    start = perf_counter()
    cmd = [shutil.which('bun'), '--no-install', '--no-env-file', 'bench/neural/'+WORKER]
    with subprocess.Popen(cmd, cwd=HERE.parents[1], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding='utf8') as worker:
        try:
            for offset in offsets(shard):
                cfg = jobs(spec['seed'], offset)
                rows, count = play(worker, actors, cfg)
                require(validate(rows, cfg) == count['runner'], 'Missing observation')
                raw = json.dumps(rows, allow_nan=False, separators=(',',':')).encode()
                name = f'{offset}.json'
                with (folder/name).open('xb') as out:
                    out.write(raw)
                files[name] = sha256(raw).hexdigest()
                total += count['runner']
                print(origin, shard, len(files), total, round(perf_counter()-start, 2), flush=True)
            worker.stdin.close()
            require(worker.wait(timeout=15) == 0, 'Worker exit')
        finally:
            if worker.poll() is None:
                worker.kill()
    require(identity(directory, origin) == spec, 'Changed assignment')
    with (folder/'complete.json').open('x') as out:
        json.dump(dict(spec=spec, files=files, total=total, seconds=perf_counter()-start),
                  out, sort_keys=True, allow_nan=False)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('origin', choices=ORIGINS)
    cli.add_argument('shard', type=int, choices=range(SHARDS))
    run(**vars(cli.parse_args()))
