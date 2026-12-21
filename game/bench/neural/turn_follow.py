"""E1224. Forecast only the continuation after a sampled Runner opening.

Use real games or isolated synthetic samples in separate processes. The
policy's streams are independent of the deal seed and opposing identity.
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

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from arena import _sample
from span_window import _bind
from turn_horizon import Rollout, evaluate, FIELD, TURNS
from turn_paired import observed
from turn_returns import regular, require
from turn_script import proof, sim

BUDGET = {'wide':4, 'cross':2, 'full':0, 'cut':0}
ROLES = tuple(f'{role}{p}' for role in BUDGET for p in (0,1))
WORKER = 'offline/turn_follow.ts'


def rng(config, i, role, draw):
    job = config['jobs'][i]
    return Random(json.dumps(['e1224',config['panel'],job['index'],job['turn'],role,draw]))


def stop(frame, turn):
    return frame['turn']>turn+2 or (frame['turn']==turn+2 and frame['main'])


class Follow(Rollout):
    def __init__(self, actor, config):
        super().__init__(actor,config)
        self.mode = config['role'][:-1]
        self.p = int(config['role'][-1])
        require(config['role'] in ROLES and config['worlds']==BUDGET[self.mode], 'Wrong budget')
        self.done, self.first, self.shadow = set(), {}, {}
        self.count = Counter()
        self.trace = [sha256() for _ in config['jobs']]

    def source(self, frame):
        n = len(self.streams)
        key = super().source(frame)
        i,b,a,w,side = key
        if b!='live':
            require(a == self.roots[i]['moves'][0] and (b=='sample')==bool(self.config['worlds']),
                    'Wrong opening or game kind')
        if n != len(self.streams):
            if b=='live':
                self.streams[key] = rng(self.config,i,'prefix',0)
            elif side=='corp':
                require(b=='sample','Private Corp frame')
                self.streams[key] = rng(self.config,i,'corp',w ^ int(self.mode=='cross'))
            else:
                self.streams[key] = rng(self.config,i,'runner',self.p)
                if b=='actual':
                    self.shadow[i] = rng(self.config,i,'runner',1-self.p)
        if b=='actual' and i not in self.done:
            if (self.mode=='cut' and i in self.first) or stop(frame,self.config['jobs'][i]['turn']):
                self.done.add(i)
                self.streams[key] = rng(self.config,i,'suffix',0)
        self.count[i,b,w] += 1
        return key

    def predict(self, frames):
        # Keep the still-identical prefixes in their own tensor. Games
        # already past the fork must not change padding or logits there.
        if frames[0]['branch']!='actual':
            return self.batch(frames)
        split = [f['i'] in self.first for f in frames]
        answers = [None]*len(frames)
        for past in (False,True):
            js = [j for j,x in enumerate(split) if x==past]
            if js:
                actions = self.batch([frames[j] for j in js])
                for j,x in zip(js,actions,strict=True):
                    answers[j] = x
        return answers

    def batch(self, frames):
        # Both policies use the same observations and memory until their
        # first disagreement. Never examine the unchosen action's outcome.
        scores = []
        def observe(_, args, result):
            scores.append((result[0]/.6).log_softmax(-1).detach().numpy())
        watch = frames[0]['branch']=='actual' and any(f['i'] not in self.first for f in frames)
        handle = self.actor.register_forward_hook(observe) if watch else None
        try:
            moves = super().predict(frames)
        finally:
            if handle is not None:
                handle.remove()
        for j,f in enumerate(frames):
            i = f['i']
            if f['root']:
                moves[j] = moves[j][0]
            if f['branch']=='sample':
                continue
            trace = self.trace[i]
            trace.update(f['row'].encode())
            if f['branch']=='actual' and i not in self.first and i not in self.done:
                other = _sample(scores[0][j:j+1],[i],self.shadow)[0]
                if other != moves[j]:
                    actions = [moves[j],other] if self.p==0 else [other,moves[j]]
                    self.first[i] = dict(actions=actions,prefix=trace.hexdigest(),
                        main=f['main'],turn=f['turn'],step=f['steps'],
                        logp=scores[0][j,actions].tolist())
            trace.update(moves[j].to_bytes(4,'little'))
        return moves

    def result(self):
        rows = []
        for i,job in enumerate(self.config['jobs']):
            root = self.roots.get(i)
            a = root['moves'][0] if root else -1
            row = dict(**job,root=root,trace=self.trace[i].hexdigest(),first=self.first.get(i),
                       prefix_rows=self.count[i,'live',-1],actual_rows=self.count[i,'actual',-1])
            if root and self.config['worlds']:
                row['paths'] = [dict(self.paths[i,a,w],rows=self.count[i,'sample',w])
                                for w in range(self.config['worlds'])]
            else:
                row['end'] = self.outcomes[i,a]
            rows.append(row)
        return rows


play = _bind(evaluate,Rollout=Follow)


def identity(path,grid,role):
    require(role in ROLES and grid in ('a','b'),'Unknown job')
    _,spec = proof(path,grid,'runner')
    code = dict(spec['code'])
    for f in (WORKER,'turn_follow.py'):
        code[f] = sha256(regular(HERE/f).read_bytes()).hexdigest()
    return dict(seed='fork-dev-1224-'+grid, panel='policies-'+grid, role=role,
                grid=grid, worker='bench/neural/'+WORKER, code=code, pins=spec['pins'],
                worlds=BUDGET[role[:-1]], limit=3000)


def config(spec,offset):
    grid = spec['grid']
    jobs = [dict(index=i,corp=f,turn=TURNS[(i+int(grid=='b'))%2])
            for i in range(offset,offset+16) for f in FIELD]
    return dict(jobs=jobs,**{k:spec[k] for k in ('seed','panel','role','worlds','limit')})


def validate(rows,cfg):
    c = Counter()
    for i,(r,j) in enumerate(zip(rows,cfg['jobs'],strict=True)):
        require({k:r[k] for k in j}==j,'Different deal')
        root = r['root']
        if root:
            require(len(set(root['moves']))==len(root['moves'])==2 and root['turn']==j['turn']
                    and all(0<=m<root['count'] for m in root['moves']),'Invalid root')
        a = root['moves'][0] if root else -1
        c['live'] += r['prefix_rows']
        if root and cfg['worlds']:
            require('end' not in r and r['first'] is None and r['actual_rows']==0 and
                    len(r['paths'])==cfg['worlds'], 'Unexpected actual input')
            for w,p in enumerate(r['paths']):
                e = p['end']
                require((e['i'],e['world'],e['candidate'],e['branch'])==(i,w,a,'sample')
                        and e['kind'] in ('terminal','invalid','horizon'), 'Wrong sample')
                c['sample'] += p['rows']
        else:
            e = r['end']
            require('paths' not in r and observed(e) and (e['i'],e['world'],e['candidate'],e['branch'])==
                    (i,-1,a,'actual' if root else 'live'),'Wrong actual outcome')
            c['actual'] += r['actual_rows']
    return c


def run(path,grid,role):
    spec = identity(path,grid,role)
    torch.manual_seed(1199)
    torch.use_deterministic_algorithms(True)
    actor,_,pins = sim.load(grid)
    require(pins==spec['pins'],'Different policy')
    folder = path/f'turn-follow-e1224-{grid}-{role}'
    folder.mkdir(exist_ok=False)
    counts,files = Counter(),{}
    start = perf_counter()
    cmd = [shutil.which('bun'),'--no-install','--no-env-file',spec['worker']]
    with subprocess.Popen(cmd,cwd=HERE.parents[1],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                          encoding='utf8') as worker:
        try:
            for offset in range(0,144,16):
                cfg = config(spec,offset)
                rows,count = play(worker,actor,cfg)
                require(validate(rows,cfg)==count,'Incomplete input counts')
                raw = json.dumps(rows,allow_nan=False,separators=(',',':')).encode()
                name = f'{offset}.json'
                with (folder/name).open('xb') as f:
                    f.write(raw)
                files[name] = sha256(raw).hexdigest()
                counts.update(count)
                print(grid,role,offset+16,dict(counts),round(perf_counter()-start,2),flush=True)
            worker.stdin.close()
            require(worker.wait(timeout=15)==0,'Worker error')
        finally:
            if worker.poll() is None:
                worker.kill()
    require(identity(path,grid,role)==spec,'Evidence changed')
    with (folder/'complete.json').open('x') as out:
        json.dump(dict(spec=spec,counts=counts,files=files,seconds=perf_counter()-start),
                  out,sort_keys=True,allow_nan=False)


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('path',type=Path)
    cli.add_argument('grid',choices=('a','b'))
    cli.add_argument('role',choices=ROLES)
    run(**vars(cli.parse_args()))
