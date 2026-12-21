"""E1219. Couple the Runner's own sampling through two turns.

Two additional synthetic batches complete the world x Corp x Runner
crossing. Two real batches per grid measure outcomes of each contingent
policy from both root actions. Forecasts and outcomes never mix in play.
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

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from span_window import _bind
import turn_factor as sim
import turn_repeat as real
from turn_returns import receipts, regular, require

ROLES = ('runner', 'corp', 'zero', 'one')
REPLICA = 3


def stream(config, i, draw, side):
    job = config['jobs'][i]
    return Random(json.dumps([config['seed'], job['index'], job['corp'], job['turn'],
                              'sample', draw, side]))


class Split(sim.Cross):
    def source(self, frame):
        n = len(self.streams)
        key = super().source(frame)
        i, branch, _, world, side = key
        if self.swap and len(self.streams) > n and branch == 'sample' and side != self.config['role']:
            # Cross swapped both streams. Put just the other seat back.
            self.streams[key] = stream(self.config, i, world, side)
        return key


class Script(real.Repeat):
    def __init__(self, actor, config):
        super().__init__(actor, config)
        self.exited = set()
        self.followed = Counter()

    def source(self, frame):
        n = len(self.streams)
        key = super().source(frame)
        i, branch, a, _, side = key
        if branch == 'actual':
            require(side == 'runner', 'Private opponent input')
            job = self.config['jobs'][i]
            offset = frame['turn']-job['turn']
            require(offset >= 0, 'Turn reversal')
            if len(self.streams) > n:
                self.streams[key] = stream(self.config, i, ROLES.index(self.config['role'])-2, side)
            if key not in self.exited:
                if (frame['main'] and offset >= 2) or offset > 2:
                    seed = [self.config['seed'], job['index'], job['corp'], job['turn'], 'tail-e1219']
                    self.streams[key] = Random(json.dumps(seed))
                    self.exited.add(key)
                elif frame['main'] and frame['count'] > 1:
                    self.followed[i,a] += 1
        return key

    def result(self):
        rows = super().result()
        for i, r in enumerate(rows):
            r['later_main'] = {a: self.followed[i,int(a)] for a in r['actual']}
        return rows


synthetic = _bind(sim.evaluate, Cross=Split)
actual = _bind(real.evaluate, Rollout=Script)


def proof(path, grid, role):
    require(role in ROLES and grid in 'ab' and len(grid) == 1, 'Bad schedule')
    refs, ev = sim.locked(path, grid)
    _, prior = receipts(path, grid, REPLICA)
    runtime = shutil.which('bun')
    worker = 'turn_factor' if role in ROLES[:2] else 'turn_repeat'
    require(runtime and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and torch.get_num_threads() == 1, 'Need CPU and Bun')
    code = prior['evidence']['code']
    for f in ('offline/turn_factor.ts', 'turn_script.py'):
        code[f] = sha256(regular(HERE/f).read_bytes()).hexdigest()
    require(all(sha256(regular(HERE/k).read_bytes()).hexdigest() == v for k,v in code.items())
            and sim.reference_hash() == ev['reference'] and str(torch.__version__) == ev['torch']
            and subprocess.check_output([runtime,'--version'], text=True).strip() == ev['runtime'],
            'Pinned evaluator changed')
    return refs, dict(seed=ev['seed'], grid=grid, role=role, pins=ev['pins'], code=code,
                      worker='bench/neural/offline/'+worker+'.ts', parent=sim.ORIGINAL, replica=REPLICA)


def validate(rows, ref, simulated):
    if simulated:
        sim.verify(rows, ref)
    else:
        real.verify(rows, ref, REPLICA)
        for r in rows:
            require(set(r['later_main']) == set(r['actual']) and all(
                type(n) is int and 0 <= n <= r['actual'][a]['steps'] for a,n in r['later_main'].items()),
                'Bad continuation counts')


def run(path, grid, role):
    refs, spec = proof(path, grid, role)
    torch.manual_seed(1199)
    torch.use_deterministic_algorithms(True)
    actor, _, pins = sim.load(grid)
    require(pins == spec['pins'], 'Wrong policy')
    folder = path/f'turn-script-e1219-{grid}-{role}'
    folder.mkdir(exist_ok=False)
    counts, files = Counter(), {}
    simulated = role in ROLES[:2]
    start = perf_counter()
    cmd = [shutil.which('bun'), '--no-install', '--no-env-file', spec['worker']]
    with subprocess.Popen(cmd, cwd=HERE.parents[1], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          encoding='utf8') as proc:
        try:
            for offset in range(0, 144, 16):
                ref = refs[3*offset:3*offset+48]
                jobs = [{k:r[k] for k in ('index','corp','turn')} for r in ref]
                config = dict(seed=spec['seed'], jobs=jobs, worlds=2, limit=3000, role=role)
                if simulated:
                    rows, count = synthetic(proc, actor, config, True)
                else:
                    rows, count = actual(proc, actor, dict(config,replica=REPLICA))
                validate(rows, ref, simulated)
                raw = json.dumps(rows, allow_nan=False, separators=(',',':')).encode()
                name = f'{offset}.json'
                with (folder/name).open('xb') as f:
                    f.write(raw)
                files[name] = sha256(raw).hexdigest()
                counts.update(count)
                print(grid, role, offset+16, dict(counts), round(perf_counter()-start,2), flush=True)
            proc.stdin.close()
            require(proc.wait(timeout=15) == 0, 'Worker error')
        finally:
            if proc.poll() is None:
                proc.kill()
    require(proof(path, grid, role)[1] == spec, 'Evidence changed during play')
    with (folder/'complete.json').open('x') as out:
        json.dump(dict(spec=spec, files=files, counts=counts),out,sort_keys=True,allow_nan=False)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('path',type=Path)
    cli.add_argument('grid',choices=('a','b'))
    cli.add_argument('role',choices=ROLES)
    run(**vars(cli.parse_args()))
