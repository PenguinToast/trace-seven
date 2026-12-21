"""E1232. Full-game test of the frozen, one-turn and two-turn agents.

From operator game/, run plan_field.py .neural ORIGIN SHARD with CUDA
hidden. No weights except the learned projection change in this study.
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
sys.path.insert(0,str(HERE))
from arena import _draws, _sample
from model import batch_rows, state_width
from plan_features import main_menu
from plan_fit import PINS, start
from plan_memory import Plan, features, tilt, window
from span_window import _bind
from turn_switch import (FIELD, LIMIT, ORIGINS, WORKER, Game, Switch, evaluate,
                         identity as lineage, policy, read, regular, require)
from wire import words

FIT = '4d60900f28226866cdfe9e6109bc588b0eb16a1dc30e1d03a5795c43e8b8a801'
ARMS = ('base','random','one','two')
SHARDS, WIDTH = 3,4


def identity(directory, origin):
    base = lineage(directory,origin)
    fit = read(directory/'plan-fit-e1232.json',FIT)
    require(tuple(fit['pins'])==PINS and fit['meta'][ORIGINS.index(origin)]['parent']==base['pins'][0]
            and len(fit['w'])==192 and np.isfinite(fit['w']).all(), 'Wrong parent or fitted policy')
    files = ('plan_field.py','plan_memory.py','plan_fit.py','plan_features.py')
    return dict(parent=base, fit=FIT, seed='plan-e1232-'+origin[0],
                code={f:sha256(regular(HERE/f).read_bytes()).hexdigest() for f in files})


def models(directory, spec):
    pin = spec['parent']['pins'][0]
    net = policy(directory/'sustain-field-e1148/weights'/(pin+'.pt'),pin,'manual-compact-9-pass')
    fit = read(directory/'plan-fit-e1232.json',spec['fit'])
    return net, dict(random=start(),trained=torch.tensor(fit['w'],dtype=torch.float32))


def offsets(shard):
    require(0<=shard<SHARDS and 144%(WIDTH*SHARDS)==0,'Unexpected worker')
    return range(shard*WIDTH,144,WIDTH*SHARDS)


def jobs(seed, offset):
    return dict(seed=seed,limit=LIMIT,worlds=0,jobs=[
        dict(index=i,corp=foe,arm=k,turn=3) for i in range(offset,offset+WIDTH) for foe in FIELD for k in ARMS])


class Agent(Switch):
    def __init__(self, actors, config):
        self.net,self.weights = actors
        self.rows = Counter()
        zero = torch.zeros(state_width(self.net))
        self.games = [Game(j,zero) for j in config['jobs']]
        self.plans = [Plan(1 if j['arm']=='one' else 2) for j in config['jobs']]
        self.rng = [Random(json.dumps(['plan-policy-e1232',config['seed'][-1],j['index']]))
                    for j in config['jobs']]

    @torch.inference_mode()
    def respond(self, batch):
        ids = [f['i'] for f in batch]
        require(len(set(ids))==len(ids) and min(ids)>=0 and max(ids)<len(self.games),'Bad indices')
        rows = [words(f['row']) for f in batch]
        x = batch_rows(rows,self.net.device,self.net.spec)
        sizes = np.array([f['count'] for f in batch])
        require(np.array_equal(sizes,[r[1] for r in rows]) and
                np.array_equal(main_menu(x[0].numpy()),[f['main'] for f in batch]) and
                np.array_equal(x[0][:,2].numpy(),[f['turn'] for f in batch]),'Mismatched decision phase')
        memory = torch.stack([self.games[i].memory[0] for i in ids])
        saved = []
        with self.net.policy[-1].register_forward_pre_hook(lambda m,args: saved.append(args[0])):
            logits,_,_,after = self.net(*x, hidden=memory, compute_belief=False)
        scores = (logits/.6).log_softmax(-1)
        legal = np.arange(scores.shape[1]) < sizes[:,None]
        require(len(saved)==1 and saved[0].shape[:2]==scores.shape and
                np.array_equal(np.isfinite(scores.numpy()),legal),'Invalid decision layout')
        draws = _draws(ids,self.rng)
        plain = _sample(scores.numpy(),ids,self.rng,draws)
        phases,probes = [],{}
        for j,i in enumerate(ids):
            g,f = self.games[i],batch[j]
            g.memory[0] = after[j].clone()
            phase = g.phase(f)
            phases.append(phase)
            key = (i//len(ARMS),g.trace.digest())
            prefix = (f['row'],f['turn'],f['steps'],plain[j])
            require(probes.setdefault(key,prefix)==prefix,'Changed common prefix')
            if phase not in ('first','later') or g.job['arm']=='base':
                continue
            n = f['count']
            p = scores[j,:n].double().softmax(0).float()
            z = features(saved[0][j,:n],p)
            w = self.weights['random' if g.job['arm']=='random' else 'trained']
            d = tilt(z,p,w)
            plan = self.plans[i]
            fresh = not plan.turn or window(g.turn,plan.duration)!=plan.bucket
            q = plan.propose(g.turn,p,d)
            require(torch.isfinite(q).all() and (q>=0).all() and abs(q.sum().item()-1)<2e-6
                    and (not fresh or torch.equal(p,q)),'Bad conditional distribution')
            # Leave every clean log probability unchanged on a fresh sign.
            odds = float(np.tanh(plan.odds))
            scores[j,:n] += torch.log1p(odds*d)
            g.tally['reset'] += int(fresh)
            g.tally['tv'] += float(.5*(q-p).abs().sum())
        moves = _sample(scores.numpy(),ids,self.rng,draws)
        for j,i in enumerate(ids):
            g,f = self.games[i],batch[j]
            a = moves[j]
            require(0<=a<f['count'],'Illegal action')
            plan = self.plans[i]
            if plan.pending is not None:
                if plan.odds == 0.:
                    require(a==plain[j],'Changed neutral draw')
                plan.commit(a)
            else:
                require(a==plain[j],'Unintended intervention')
            g.tally[phases[j]] += 1
            g.tally['different'] += int(a!=plain[j])
            g.trace.update(f['row'].encode())
            g.trace.update(a.to_bytes(4,'little'))
        self.rows['runner'] += len(ids)
        return moves


play = _bind(evaluate,Rollout=Agent)


def validate(rows,cfg):
    total,ends = 0,{}
    for i,(r,j) in enumerate(zip(rows,cfg['jobs'],strict=True)):
        require(all(r[k]==v for k,v in j.items()) and 0<r['steps']<=LIMIT and
                r['winner'] in ('corp','runner') and len(bytes.fromhex(r['trace']))==32,'Invalid result')
        key,end = (i//len(ARMS),r['trace']),(r['steps'],r['winner'])
        require(ends.setdefault(key,end)==end,'Conflicting winners')
        c = Counter(r['tally'])
        main = c['first']+c['later']
        n = main+c['forced']+c['other']
        require(0<=main<=n<=r['steps'] and 0<=c['reset']<=c['first'] and
                0<=c['different']<=main-c['reset'] and 0<=c['tv']<=main,'Invalid counts')
        if j['arm']=='base':
            require(c['reset']==c['different']==c['tv']==0,'Changed control')
        elif j['arm']=='one':
            require(c['reset']==c['first'],'Missed reset')
        else:
            require(c['first']<=2*c['reset'],'Missing window')
        total += n
    return total


def run(directory,origin,shard):
    require(os.getenv('CUDA_VISIBLE_DEVICES')=='-1' and torch.get_num_threads()==1,'Single-thread CPU only')
    torch.manual_seed(1232)
    torch.use_deterministic_algorithms(True)
    spec = identity(directory,origin)
    actors = models(directory,spec)
    folder = directory/f'plan-field-e1232-{origin}-{shard}'
    folder.mkdir(exist_ok=False)
    files,total = {},0
    initial = perf_counter()
    cmd = [shutil.which('bun'),'--no-install','--no-env-file','bench/neural/'+WORKER]
    with subprocess.Popen(cmd,cwd=HERE.parents[1],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                          encoding='utf8') as worker:
        try:
            for offset in offsets(shard):
                cfg = jobs(spec['seed'],offset)
                rows,count = play(worker,actors,cfg)
                require(validate(rows,cfg)==count['runner'],'Missing observation')
                raw = json.dumps(rows,allow_nan=False,separators=(',',':')).encode()
                name = f'{offset}.json'
                with (folder/name).open('xb') as out:
                    out.write(raw)
                files[name] = sha256(raw).hexdigest()
                total += count['runner']
                print(origin,shard,len(files),total,round(perf_counter()-initial,2),flush=True)
            worker.stdin.close()
            require(worker.wait(timeout=15)==0,'Worker exit')
        finally:
            if worker.poll() is None:
                worker.kill()
    require(identity(directory,origin)==spec,'Changed policy or engine')
    with (folder/'complete.json').open('x') as out:
        json.dump(dict(spec=spec,files=files,total=total,seconds=perf_counter()-initial),
                  out,sort_keys=True,allow_nan=False)


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory',type=Path)
    cli.add_argument('origin',choices=ORIGINS)
    cli.add_argument('shard',type=int,choices=range(SHARDS))
    run(**vars(cli.parse_args()))
