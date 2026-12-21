"""Fit the E1232 shared binary plan on historical self-play only.

One 192-dimensional linear map, 16 full-batch Adam steps, fixed a
priori. Train against ordinary .8 advantages. Scores on the archived
holdout are diagnostics, not an estimate of deployed win rate.
"""
from argparse import ArgumentParser
from hashlib import sha256
from io import BytesIO
import json
import math
import os
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
from dual_report import require
from plan_memory import conditional, features, tilt


PINS = (
    '059766467f670a8217184ea880a264ffd9031f64974478d3e305d310b4c9ce2d',
    'beae5120019f0a9b4d4819421673f48e7a6f6f514c2de03e1502afb21f4bdf32',
    '398acf8a9c456e972ed62fafcc08b871974ee383b836b7aca54b6ff9c4b1083b',
    '0ee9602d3c2a9c61f30662bf35501b2804ca6da27999043fc04b6b8f0d7f6f42',
)
SEED = 1232


def start():
    return torch.randn(192,generator=torch.Generator().manual_seed(SEED))/math.sqrt(192)


def segments(game, turn, duration=2):
    require(game.ndim==1 and len(game) and turn.shape==game.shape and np.all(turn>=1) and
            np.all(np.diff(game)>=0) and np.all((np.diff(turn)>=0)|(np.diff(game)>0))
            and duration in (1,2), 'Nonchronological plan histories')
    first = np.r_[True,(np.diff(game)!=0)|(np.diff((turn-1)//duration)!=0)]
    group = first.cumsum()-1
    step = np.arange(len(game))-np.flatnonzero(first)[group]
    return torch.from_numpy(group), torch.from_numpy(step)


def sources(folder):
    require(len(PINS)==4,'Missing training provenance')
    samples,meta = [],[]
    for i,pin in enumerate(PINS):
        f = folder/f'plan-features-e1232-{i}.npz'
        require(f.is_file() and not f.is_symlink(), 'Missing features')
        raw = f.read_bytes()
        require(sha256(raw).hexdigest()==pin, 'Unexpected training batch')
        with np.load(BytesIO(raw),allow_pickle=False) as z:
            meta.append(json.loads(z['meta'].item()))
            require(meta[-1]['slot']==i, 'Changed order')
            n,match,turn,step = (z[k] for k in ('n','game','turn','step'))
            require(len(n) and n.shape==match.shape==step.shape==turn.shape and
                    (n>1).all() and (match>=0).all() and (match<430).all() and
                    np.all((np.diff(match)!=0)|(np.diff(step)>0)), 'Malformed game order')
            samples.append(dict(game=i*430+match,match=match,turn=turn,n=n,p=z['mass'],
                                chosen=z['selected'],adv=z['advantage'],z=z['feature']))
    require(len({m['registration'] for m in meta})==1 and len({m['parent'] for m in meta})==4,
            'Expected common registrations and independent policies')
    return {k:np.concatenate([s[k] for s in samples]) for k in samples[0]},meta


def prepare(data, held):
    take = (data['match']%3==0)==held
    group,step = segments(data['game'][take],data['turn'][take])
    n = data['n'][take]
    chosen = torch.from_numpy(data['chosen'][take])
    active = torch.arange(int(n.max()))<torch.from_numpy(n[:,None])
    flat = np.repeat(take,data['n'])
    p = torch.zeros(active.shape)
    p[active] = torch.from_numpy(data['p'][flat])
    z = torch.from_numpy(data['z'][flat]).float()
    require(z.shape==(int(n.sum()),192) and torch.isfinite(z).all() and
            torch.equal(p.sum(1),torch.ones(len(n))) and (p>=0).all() and
            (p[torch.arange(len(n)),chosen]>0).all(), 'Inconsistent policy partitions')
    # Reuse the inference feature transform in bounded blocks.
    offset,parts = 0,[]
    for a in range(0,len(n),512):
        mask = active[a:a+512]
        length = int(mask.sum())
        pad = z.new_zeros(*mask.shape,192)
        pad[mask] = z[offset:offset+length]
        parts.append(torch.vmap(features)(pad,p[a:a+512])[mask])
        offset += length
    x = torch.cat(parts)
    return x,p,active,chosen,torch.from_numpy(data['adv'][take]),group,step


def evaluate(w, items):
    x,p,active,chosen,adv,group,steps = items
    y = p.new_zeros(p.shape)
    y[active] = .45*torch.tanh(x@w)
    d = y-(p*y).sum(1,keepdim=True)
    ratio = conditional(d,chosen,group,steps)
    require(torch.isfinite(ratio).all() and (ratio>=.099).all() and
            torch.allclose((ratio*p).sum(1),torch.ones(len(p)),atol=2e-6), 'Invalid likelihood')
    a = ratio[torch.arange(len(p)),chosen]-1
    clipped = torch.minimum(a*adv,a.clamp(-.2,.2)*adv)
    with torch.no_grad():
        report = dict(choices=len(p),windows=int(group[-1])+1, objective=float(clipped.mean()),
                      raw=float((a*adv).mean()), tv=float((.5*p*(ratio-1).abs()).sum()/len(p)),
                      kl=float((p*ratio*ratio.log()).sum()/len(p)))
    return clipped.mean(),report


def fit(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES')=='-1' and not torch.cuda.is_available(),'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    data,meta = sources(folder)
    train = prepare(data,False)
    w = start().requires_grad_(True)
    opt = torch.optim.Adam([w],lr=.015)
    for i in range(16):
        opt.zero_grad(set_to_none=True)
        obj,report = evaluate(w,train)
        (-obj).backward()
        require(torch.isfinite(w.grad).all(), 'Nonfinite training')
        opt.step()
        if not i:
            print('initial',report,flush=True)
    with torch.no_grad():
        _,trained = evaluate(w,train)
        held = prepare(data,True)
        _,initial = evaluate(start(),held)
        _,result = evaluate(w,held)
    out = dict(pins=PINS,meta=meta,seed=SEED,steps=16,train=trained,initial=initial,
               check=result,w=w.detach().tolist())
    raw = json.dumps(out,allow_nan=False,sort_keys=True).encode()
    with (folder/'plan-fit-e1232.json').open('xb') as fp:
        fp.write(raw)
    print('fit',trained,'held before',initial,'held after',result,'sha256',sha256(raw).hexdigest())


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    fit(**vars(cli.parse_args()))
