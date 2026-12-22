"""E1517. Commit to a contingent four-choice Runner plan on ordinary deals.

From operator game/, run click_sequence.py a 0 (repeat for a/b, 0/1).
One preview and one independent live batch per chunk. Only program bits
cross from previews. No actual menu index, hidden state or simulated
card identity crosses over. Recompute both options at every live menu.
"""
from argparse import ArgumentParser
from collections import Counter, defaultdict
from contextlib import contextmanager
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
from arena import _sample
from controls import reference_hash
from dual_report import require
from model import batch_rows
from peer_follow import save
from span_window import _bind
from turn_exact import Shared
from turn_field import policy
from turn_horizon import FIELD, Rollout, evaluate
from wire import words


ROOT = Path('.neural')
OUTPUT = ROOT/'click-sequence-e1517'
REPORT = '1b876a25cc64ab6e8879dd0d235148fdacdf46dd08cde61ad33b93f6b8c19852'
REFERENCE = '38eae06d0f35b8afd8fcd6180aeeebcdeba4d3ed4e391ab0d73c7b18022a95f5'
ARMS = ('plain', 'opening', 'root', 'second', 'third', 'joint', 'short', 'staged')
WIDTH, WORLDS = 2, 4
SCRIPTS = ('offline/click_sequence.ts', 'offline/turn_follow.ts')


def choose(one, two):
    if two is None:
        require(one is None, 'Partial fallback')
        return dict.fromkeys(ARMS, 0)
    scores = np.array([one, two], dtype=np.float64)
    require(scores.shape == (2, 16, WORLDS) and (np.abs(scores) <= 1).all(), 'Invalid forecasts')
    early, late = scores.mean(axis=2)
    joint = int(late.argmax())
    start = 8*int(late.reshape(2, 8).mean(axis=1).argmax())
    return dict(plain=0, opening=8*int(late[8] > late[0]), root=joint & 8,
                second=joint & 12, third=joint & 14, joint=joint, short=int(early.argmax()),
                staged=start+int(late[start:start+8].argmax()))


def table(paths):
    require(set(paths) == {(c, w) for c in range(16) for w in range(WORLDS)}, 'Incomplete grid')
    values = np.empty((2, 16, WORLDS))
    for (c, w), path in paths.items():
        end = path['end']
        if end['kind'] == 'invalid':
            return None, None, end['reason']
        for j, name in enumerate(('one', 'two')):
            if name in path:
                v = path[name]
            elif end['kind'] == 'terminal' and end['winner'] in ('runner', 'corp'):
                v = 1. if end['winner'] == 'runner' else -1.
            else:
                return None, None, 'missing-landmark'
            values[j, c, w] = v
    return values[0].tolist(), values[1].tolist(), None


def voluntary(frame):
    return frame['side'] == 'runner' and frame['main'] and frame['count'] > 1


def alternate(code, frame, turn, ordinal):
    return (voluntary(frame) and frame['turn'] == turn and 0 <= ordinal < 4
            and bool(code & (8 >> ordinal)))


class Sequence(Rollout):
    def __init__(self, actor, config):
        super().__init__(actor, config)
        self.preview = config['worlds'] == WORLDS
        self.counts, self.changes = Counter(), Counter()
        self.history = defaultdict(sha256)
        self.rng = {}

    def draw(self, key, f):
        i, branch, _, world, seat = key
        job = self.config['jobs'][i]
        # Fixed, independent of deal RNG, program, rival, and (for the
        # Runner) sampled world. Timing responses don't consume main draws.
        bucket = 'click' if voluntary(f) else f['phase']
        stream = (key, f['turn'], bucket)
        if stream not in self.rng:
            address = (job['grid'], job['index'], job['turn'], seat, f['turn'], bucket,
                       world if seat == 'corp' else None, branch == 'live')
            # Root draws also use the live stream. Branches start fresh.
            self.rng[stream] = Random('choice-e1517/'+json.dumps(address))
        return self.rng[stream].random()

    @torch.inference_mode()
    def predict(self, frames):
        keys = [self.source(f) for f in frames]
        require(len(set(keys)) == len(keys), 'Repeated key')
        rows = [words(f['row']) for f in frames]
        inputs = batch_rows(rows, self.actor.device, self.actor.spec)
        logits, values, _, hidden = self.actor(*inputs, hidden=torch.stack([self.states[k] for k in keys]),
                                               compute_belief=False)
        scores = (logits/.6).log_softmax(-1).numpy()
        draws = np.array([self.draw(k, f) for k, f in zip(keys, frames)])
        moves = _sample(scores, keys, self.streams, draws=draws)
        answers = []
        for j, (key, f, move) in enumerate(zip(keys, frames, moves, strict=True)):
            i, branch, a, w, side = key
            n = f['count']
            require(f['kind'] == 'decision' and n == rows[j][1] and 0 <= move < n
                    and np.isfinite(scores[j, :n]).all() and not np.isfinite(scores[j, n:]).any(),
                    'Bad menu')
            job = self.config['jobs'][i]
            self.states[key] = hidden[j].clone()
            self.rows[branch] += 1
            if branch != 'sample':
                h = self.history[i]
                h.update(len(rows[j]).to_bytes(4, 'little'))
                h.update(rows[j])
            if f['root']:
                require(branch == 'live' and i not in self.roots and voluntary(f)
                        and f['turn'] == job['turn'] and len(f['kinds']) == n, 'Bad root')
                scores[j, move] = -np.inf
                pair = [move, int(scores[j, :n].argmax())]
                self.roots[i] = dict(moves=pair, prefix=h.hexdigest(), step=f['steps'],
                                     kinds=[f['kinds'][m] for m in pair], count=n)
                if self.preview:
                    answers.append(pair)
                    continue
                move = pair[job['code'] >> 3]
                self.counts[key] = 1
                self.changes[key] = job['code'] >> 3
            elif branch != 'live':
                require((branch == 'sample') == self.preview, 'Unexpected branch')
                code = job['code']
                if self.preview:
                    code |= 8*self.roots[i]['moves'].index(a)
                    path = self.paths.setdefault((i, a, w), {})
                    if f['ownTurn']:
                        name = {1: 'one', 2: 'two'}[f['ownTurn']]
                        require(side == 'runner' and name not in path, 'Bad landmark')
                        path[name] = float(values[j])
                        if name == 'two':
                            move = None
                if voluntary(f) and f['turn'] == job['turn']:
                    if alternate(code, f, job['turn'], 1+self.counts[key]):
                        scores[j, move] = -np.inf
                        move = int(scores[j, :n].argmax())
                        self.changes[key] += 1
                    self.counts[key] += 1
            if branch != 'sample':
                h.update(move.to_bytes(4, 'little'))
            answers.append(move)
        return answers

    def result(self):
        grouped = []
        for base in range(0, len(self.config['jobs']), 8):
            root = self.roots.get(base)
            jobs = self.config['jobs'][base:base+8]
            row = {k: jobs[0][k] for k in ('grid', 'index', 'turn', 'corp')}
            paths, actual = {}, {}
            for k, job in enumerate(jobs):
                i = base+k
                require(self.roots.get(i) == root and all(job[t] == v for t, v in row.items()),
                        'Different repeated prefix')
                if self.preview and root:
                    for bit, candidate in enumerate(root['moves']):
                        for w in range(WORLDS):
                            paths[8*bit+k, w] = self.paths[i, candidate, w]
                    continue
                code = job['code']
                a = root['moves'][code >> 3] if root else -1
                e = self.outcomes[i, a]
                keys = [(i, b, m, -1, 'runner') for b, m in (('live', -1), ('actual', a))]
                outcome = dict(winner=e['winner'], kind=e['kind'], steps=e['steps'],
                               mains=sum(self.counts[t] for t in keys),
                               changes=sum(self.changes[t] for t in keys), trace=self.history[i].hexdigest())
                require(actual.setdefault(code if root else 0, outcome) == outcome,
                        'Duplicate program did not replay exactly')
            if self.preview:
                one, two, issue = table(paths) if root else (None, None, 'no-root')
                grouped.append(dict(**row, root_info=root, one=one, two=two, issue=issue,
                                    choices=choose(one, two), missed=actual.get(0),
                                    cost=sum(p['end']['steps'] for p in paths.values())))
            else:
                grouped.append(dict(**row, root_info=root,
                                    **{arm: actual[job['code']] for arm, job in zip(ARMS, jobs, strict=True)}))
        return grouped


play = _bind(evaluate, Rollout=Sequence)


def schedule(grid, start):
    return [dict(grid=grid, index=i, turn=(3, 6)[(i+int(grid == 'b')) % 2], corp=corp)
            for i in range(start, start+WIDTH) for corp in FIELD]


def join(jobs, previews, results):
    rows = []
    for job, p, r in zip(jobs, previews, results, strict=True):
        require(all(p[k] == r[k] == v for k, v in job.items()) and p['root_info'] == r['root_info'],
                'Prefix did not replay')
        require(choose(p['one'], p['two']) == p['choices'] and (p['issue'] is None) == (p['two'] is not None),
                'Invalid selector')
        if not p['root_info']:
            require(p['issue'] == 'no-root' and p['missed'] == r['plain'], 'No-root replay mismatch')
        same = {}
        for arm, code in p['choices'].items():
            out = r[arm]
            used = min(4, out['mains'])
            active = code >> (4-used)
            require(out['changes'] == active.bit_count() and bool(used) == bool(p['root_info'])
                    and same.setdefault((used, active), out) == out, 'Inconsistent execution')
        rows.append({**p, **r})
    return rows


@contextmanager
def worker(bun, script):
    cmd = [bun, '--no-install', '--no-env-file', str(HERE/script)]
    with subprocess.Popen(cmd, cwd=HERE.parents[1], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding='utf8') as proc:
        try:
            yield proc
            proc.stdin.close()
            require(proc.wait(timeout=15) == 0, 'Turn worker failed')
        finally:
            if proc.poll() is None:
                proc.kill()


def pins(grid):
    source = ROOT/'traverse-field-e1343'
    raw = (source/'through-240.json').read_bytes()
    require(sha256(raw).hexdigest() == REPORT and reference_hash() == REFERENCE, 'Changed field')
    pin = json.loads(raw)['panels']['traverse-'+grid][f'lane{"ab".index(grid)}-240']['sha']
    bun = shutil.which('bun')
    require(bun, 'Bun required')
    files = (*SCRIPTS, 'offline/turn_rollout.ts', 'offline/turn_branch.ts', 'click_sequence.py',
             'turn_horizon.py', 'turn_field.py', 'turn_exact.py', 'span_window.py', 'peer_follow.py')
    evidence = dict(report=REPORT, reference=REFERENCE, runner=pin, torch=str(torch.__version__),
                    bun=subprocess.check_output([bun, '--version'], text=True).strip(),
                    code={f: sha256((HERE/f).read_bytes().replace(b'\r\n', b'\n')).hexdigest() for f in files})
    return evidence, source/'weights'/(pin+'.pt'), bun


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def verify(folder, grid, start, evidence, pilot=False):
    path = folder/f'{grid}-{start}.preview.json'
    preview = json.loads(path.read_bytes())
    live = json.loads((folder/f'{grid}-{start}.live.json').read_bytes())
    require(preview['seed'] == ('click-test-' if pilot else 'click-dev-')+'e1517-'+grid, 'Wrong deals')
    require(preview['evidence'] == evidence and live['preview'] == digest(path), 'Changed preview')
    return join(schedule(grid, start), preview['rows'], live['rows'])


def read(folder=OUTPUT):
    rows = []
    for grid in 'ab':
        evidence, _, _ = pins(grid)
        for start in range(0, 144, WIDTH):
            rows.extend(verify(folder, grid, start, evidence))
    return rows


def run(grid, shard, pilot=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and torch.get_num_threads() == 1, 'CPU only')
    torch.manual_seed(1517)
    torch.use_deterministic_algorithms(True)
    evidence, weights, bun = pins(grid)
    actor = Shared(policy(weights.absolute(), evidence['runner'], 'manual-compact-9-pass'))
    folder = ROOT/'click-pilot-e1517' if pilot else OUTPUT
    folder.mkdir(exist_ok=True)
    seed = ('click-test-' if pilot else 'click-dev-')+'e1517-'+grid
    clock = perf_counter()
    with worker(bun, SCRIPTS[0]) as forecast, worker(bun, SCRIPTS[1]) as live:
        for start in range(shard*WIDTH, 2*WIDTH if pilot else 144, 2*WIDTH):
            path = folder/f'{grid}-{start}.preview.json'
            end = folder/f'{grid}-{start}.live.json'
            jobs = schedule(grid, start)
            if not path.exists():
                require(not end.exists(), 'Missing precommit')
                batch = [dict(**job, code=k) for job in jobs for k in range(8)]
                prev, counts = play(forecast, actor, dict(seed=seed, jobs=batch, worlds=WORLDS, limit=3000))
                save(path, dict(rows=prev, evidence=evidence, seed=seed, counts=counts), exclusive=True)
            pre = json.loads(path.read_bytes())
            require(pre['seed'] == seed and pre['evidence'] == evidence, 'Changed inputs')
            if not end.exists():
                addr = digest(path)
                batch = [dict(**job, code=row['choices'][arm])
                         for job, row in zip(jobs, pre['rows'], strict=True) for arm in ARMS]
                games, counts = play(live, actor, dict(seed=seed, jobs=batch, worlds=0, limit=3000))
                join(jobs, pre['rows'], games)
                save(end, dict(rows=games, preview=addr, counts=counts), exclusive=True)
            rows = verify(folder, grid, start, evidence, pilot)
            print(grid, start, round(perf_counter()-clock, 1), 'usable', sum(not r['issue'] for r in rows),
                  'frames', actor.seen, 'unique', actor.unique, flush=True)
    require(pins(grid)[0] == evidence, 'Runtime changed')


if __name__ == '__main__':
    parser = ArgumentParser()
    parser.add_argument('grid', choices=('a', 'b'))
    parser.add_argument('shard', type=int, choices=(0, 1))
    parser.add_argument('--pilot', action='store_true')
    run(**vars(parser.parse_args()))
