"""E1231. Measure the effect of changing a Runner opening distribution.

Play only the part of the two distributions that differs. Both proposals
see the same seat-visible history. Neither sees a future observation.
"""
from argparse import ArgumentParser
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
from model import batch_rows, state_width
from span_window import _bind
from turn_factor import locked
from turn_field import load
from turn_horizon import Rollout, evaluate
from turn_paired import observed
from turn_scale import inputs, preference
from wire import words


MID = 'e172a528fbb38bf0b65c7e0880f2d9203f137328beb9baf0cde5828fb61584d6'
PINS = dict(a='af7864d6ecb717fde4f3866e04760bb420cf20c31969f1698c6ea7bc4fd117af',
            b='1b4a9b686b60800de3b51237135e540e5e5615f701b9980a8fe0cbfff5c75042')
ARMS = ('parent','one','two')
WORKER = 'offline/turn_repeat.ts'


def residual(before, after):
    """Return TV and conditional laws for a move losing and gaining mass."""
    p, q = (np.asarray(x, dtype=np.float64) for x in (before, after))
    require(p.ndim == 1 and p.shape == q.shape and len(p) >= 2 and
            all((x >= 0).all() and abs(x.sum()-1) < 1e-5 for x in (p,q)), 'Invalid policy')
    diff = q/q.sum()-p/p.sum()
    a, b = np.maximum(-diff, 0.), np.maximum(diff, 0.)
    tv = float(np.abs(diff).sum()/2)
    if tv < 1e-14:
        return 0., None, None
    require(abs(a.sum()-b.sum()) < 1e-12 and min(a.sum(),b.sum()) > 0, 'Unbalanced mass')
    return tv, a/a.sum(), b/b.sum()


def pair(p, q, key):
    tv, a, b = residual(p, q)
    if not tv:
        # Zero weight. Keep the same two-branch shape as a real fork.
        return 0., [0,1]
    rng = Random(json.dumps(['e1231-root', *key]))
    return tv, [rng.choices(range(len(p)), weights=w, k=1)[0] for w in (a,b)]


def continues(arm, start, turn):
    require(arm in ARMS and turn >= start, 'Unexpected round')
    # The game increments the round on Corp's turn. Include Runner
    # reactions in the intervening Corp turn in the two-round arm.
    return turn-start < ARMS.index(arm)


class Shift(Rollout):
    def __init__(self, actors, config):
        parent, self.late, self.refs, self.arm, self.grid = actors
        super().__init__(parent, config)
        self.memory = {}
        self.traces = [sha256() for _ in self.refs]
        self.forks = {}

    @torch.inference_mode()
    def predict(self, frames):
        live = frames[0]['branch'] == 'live'
        require(all(f['side']=='runner' and f['world']==-1 and
                    f['branch']==('live' if live else 'actual') for f in frames), 'Non-Runner input')
        if not live:
            return self.suffix(frames)
        # Preserve the original prefix, including its exact batch shapes.
        raw = []
        with self.actor.register_forward_hook(lambda m, x, out: raw.append(out[0])):
            answers = super().predict(frames)
        old = (raw[0]/.6).log_softmax(-1).numpy()
        ids = [f['i'] for f in frames]
        rows = [words(f['row']) for f in frames]
        memory = torch.stack([self.memory.get(i, self.zero) for i in ids])
        logits, _, _, h = self.late(*batch_rows(rows, self.late.device, self.late.spec),
                                     hidden=memory, compute_belief=False)
        new = (logits/.6).log_softmax(-1).numpy()
        for j,(i,row,f) in enumerate(zip(ids,rows,frames,strict=True)):
            self.memory[i] = h[j].clone()
            trace = self.traces[i]
            trace.update(row.nbytes.to_bytes(4,'little'))
            trace.update(row)
            if not f['root']:
                trace.update(answers[j].to_bytes(4,'little'))
                continue
            n = f['count']
            ref = self.refs[i]
            require(self.roots[i] == ref['root'] and trace.hexdigest()==ref['prefix']
                    and preference(new[j,:n],answers[j]) == ref['observer'], 'Changed E1209 root')
            p,q = [np.exp(x[j,:n]).tolist() for x in (old,new)]
            tv,moves = pair(p,q,(self.grid,ref['index'],ref['corp'],ref['turn']))
            require(len(set(moves))==2, 'Overlapping proposals')
            self.forks[i] = dict(tv=tv, moves=moves, p=p, q=q, prefix=ref['prefix'])
            self.roots[i] = dict(self.roots[i], moves=moves)
            answers[j] = moves
        return answers

    def suffix(self, frames):
        keys = [self.source(f) for f in frames]
        require(len(keys)==len(set(keys)), 'Duplicate stream')
        use = [continues(self.arm,self.refs[f['i']]['turn'],f['turn']) for f in frames]
        for k in keys:
            if k not in self.memory:
                i = k[0]
                r = self.refs[i]
                self.memory[k] = self.memory[i].clone()
                # Shared across both actions and all three suffix arms.
                self.streams[k] = Random(json.dumps(['e1231-future',self.grid,r['index'],r['turn']]))
        rows = [words(f['row']) for f in frames]
        inputs = batch_rows(rows,self.actor.device,self.actor.spec)
        h = torch.stack([self.states[k] for k in keys])
        logits,_,_,after = self.actor(*inputs, hidden=h, compute_belief=False)
        for k,s in zip(keys,after,strict=True):
            self.states[k] = s.clone()
        if any(use):
            # Both networks consume the actual visible sequence on each
            # branch. The original stays current even while it is inactive.
            h = torch.stack([self.memory[k] for k in keys])
            alt,_,_,after = self.late(*inputs, hidden=h, compute_belief=False)
            for j,k in enumerate(keys):
                if use[j]:
                    self.memory[k] = after[j].clone()
                    logits[j] = alt[j]
        scores = (logits/.6).log_softmax(-1).numpy()
        require(np.array_equal(np.isfinite(scores), np.arange(scores.shape[1]) <
                               np.array([f['count'] for f in frames])[:,None]), 'Bad suffix policy')
        self.rows['actual'] += len(keys)
        self.rows['later'] += sum(use)
        return _sample(scores,keys,self.streams)

    def result(self):
        output = []
        for i,r in enumerate(self.refs):
            fork = self.forks.get(i)
            require(bool(fork)==bool(r['root']) and self.traces[i].hexdigest()==r['prefix'], 'Missing root')
            actual = {a:v for (j,a),v in self.outcomes.items() if j==i}
            moves = fork['moves'] if fork else [-1]
            require(set(actual)==set(moves) and all(observed(v) for v in actual.values()) and
                    (fork or actual[-1]==r['live']), 'Missing or changed outcomes')
            output.append(dict(fork=fork, ends=[actual[m] for m in moves]))
        return output


play = _bind(evaluate, Rollout=Shift)


def proof(folder, grid):
    raw = (folder/f'turn-scale-e1209-120-{grid}').read_bytes()
    require(sha256(raw).hexdigest()==PINS[grid], 'Invalid observer')
    return json.loads(raw)


def code():
    return {f:sha256((HERE/f).read_bytes()).hexdigest() for f in
            ('turn_shift.py','turn_horizon.py','turn_scale.py',WORKER,'offline/turn_rollout.ts')}


def run(folder,grid,shard):
    require(os.environ.get('CUDA_VISIBLE_DEVICES')=='-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.manual_seed(1199)
    torch.use_deterministic_algorithms(True)
    start = perf_counter()
    _, ev = locked(folder,grid)
    parent,_,pins = load(grid)
    late,digest = inputs(folder,grid,120,MID,pins['runner'])
    data = proof(folder,grid)
    bun = shutil.which('bun')
    checks = code()
    require(data['observer']==digest and pins==ev['pins'] and reference_hash()==ev['reference']
            and all(checks[f]==v for f,v in data['code'].items() if f in checks)
            and state_width(late)==state_width(parent) and late.spec==parent.spec
            and str(torch.__version__)==ev['torch'] and bun and
            subprocess.check_output([bun,'--version'],text=True).strip()==ev['runtime'], 'Changed inputs')
    path = folder/f'turn-shift-e1231-{grid}-{shard}.json'
    require(not path.exists(), 'Existing result')
    batches = []
    cmd = [bun,'--no-install','--no-env-file','bench/neural/'+WORKER]
    with subprocess.Popen(cmd,cwd=HERE.parents[1],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                          text=True,encoding='utf8') as worker:
        try:
            for start_id in range(48*shard,432,144):
                refs = data['rows'][start_id:start_id+48]
                jobs = [{k:r[k] for k in ('index','corp','turn')} for r in refs]
                config = dict(seed=data['seed'],jobs=jobs,worlds=2,limit=3000,replica=1)
                batch = {}
                for arm in ARMS:
                    rows,count = play(worker,(parent,late,refs,arm,grid),config)
                    require(arm=='parent' or all(x['fork']==y['fork'] for x,y in
                            zip(batch['parent']['rows'],rows,strict=True)), 'Changed treatment')
                    batch[arm] = dict(rows=rows,count=count)
                    print(start_id,arm,dict(count),round(perf_counter()-start,2),flush=True)
                batches.append(batch)
            worker.stdin.close()
            require(worker.wait(timeout=20)==0,'Worker exit')
        finally:
            if worker.poll() is None:
                worker.kill()
    require(checks==code() and reference_hash()==ev['reference'], 'Inputs changed during play')
    raw = json.dumps(dict(pin=PINS[grid],code=checks,grid=grid,shard=shard,batches=batches),
                     allow_nan=False,sort_keys=True).encode()
    with path.open('xb') as out:
        out.write(raw)
    print('Verified',sha256(raw).hexdigest())


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    cli.add_argument('grid',choices=('a','b'))
    cli.add_argument('shard',type=int,choices=range(3))
    run(**vars(cli.parse_args()))
