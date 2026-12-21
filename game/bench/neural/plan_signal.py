"""E1233. Compare local policy directions across sets of self-play matches.

No changes to any weights. The two-turn statistic is quadratic at the
neutral policy. It is diagnostic, not an estimate of playing strength.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
from plan_fit import prepare, require, segments, sources


def preceding(x,game,turn,duration):
    group,step = segments(game,turn,duration)
    start = np.arange(len(game))-step.numpy()
    prefix = np.vstack([np.zeros(x.shape[1]),x.cumsum(0,dtype=np.float64)])
    return prefix[:-1]-prefix[start]


def moments(x,adv,previous):
    require(x.shape==previous.shape and x.ndim==2 and adv.shape==(len(x),),'Unmatched rows')
    moment = (x*adv[:,None]).T@previous
    return (moment+moment.T)*.5


def bases(x,a,one,two):
    current = x.T@a
    require(np.linalg.norm(current)>0,'No direct signal')
    totals = dict(within=moments(x,a,one),across=moments(x,a,two-one),both=moments(x,a,two))
    require(np.allclose(totals['both'],totals['within']+totals['across'],atol=1e-8),'Lost pairs')
    return dict(direct=current/np.linalg.norm(current),
                **{k:np.linalg.eigh(t)[1][:,-1] for k,t in totals.items()})


def projections(x,a,one,two,match,directions):
    groups,index = np.unique(match,return_inverse=True)
    values = {}
    for k,w in directions.items():
        v = a*(x@w)
        if k!='direct':
            v *= {'within':one,'across':two-one,'both':two}[k]@w
        values[k] = np.bincount(index,weights=v)
    return groups,np.bincount(index),values


def sample(data,held):
    x,p,mask,choice,adv,_,_ = prepare(data,held)
    pos = (data['match']%3==0)==held
    length = data['n'][pos]
    require(np.array_equal(mask.sum(1).numpy(),length),'Inconsistent action counts')
    x = x.numpy().astype(np.float64)
    starts = np.r_[0,length.cumsum()[:-1]]
    mean = np.add.reduceat(x*p[mask].numpy()[:,None],starts,axis=0)
    x = x[starts+choice.numpy()]-mean
    game,turn = data['game'][pos],data['turn'][pos]
    return (x,adv.numpy().astype(np.float64),preceding(x,game,turn,1),
            preceding(x,game,turn,2),data['match'][pos])


def temperature_projection(data,w,held,slope=None):
    """Project a fixed direct direction onto a global temperature change.

    Select the coefficient by weighting legal options under their clean
    probabilities, without access to check outcomes. Hold that fitted
    coefficient fixed when scoring the separate pairs.
    """
    x,p,active,choice,adv,_,_ = prepare(data,held)
    use = (data['match']%3==0)==held
    size = data['n'][use]
    starts = np.r_[0,size.cumsum()[:-1]]
    prob = p[active].numpy().astype(np.float64)
    def center(v):
        return v-np.repeat(np.add.reduceat(prob*v,starts),size)
    score = center(x.numpy().astype(np.float64)@w)
    # Zero-mass options make no contribution or draw.
    logit = center(np.log(np.where(prob>0,prob,1.)))
    xx = (prob*score)@score
    yy = (prob*logit)@logit
    xy = (prob*score)@logit
    require(xx>0 and yy>0 and held==(slope is not None),'Invalid projection')
    if not held:
        slope = xy/yy
    draw = starts+choice.numpy()
    _,index = np.unique(data['match'][use],return_inverse=True)
    n = np.bincount(index)
    wt = np.random.default_rng(1233).multinomial(len(n),np.ones(len(n))/len(n),10000)
    values = {}
    for k,v in [('direct',score),('temperature',slope*logit),('residual',score-slope*logit)]:
        metrics = {}
        for name,label in [('advantage',adv.numpy()),('terminal',data['terminal'][use])]:
            rows = np.bincount(index,weights=label*v[draw])
            metrics[name] = dict(mean=float(rows.sum()/len(draw)),
                                 interval=np.quantile((wt@rows)/(wt@n),[.025,.975]).tolist())
        values[k] = metrics
    return dict(slope=float(slope),cosine=float(xy/np.sqrt(xx*yy)),values=values)


def projected(folder, data, w):
    from plan_fit import PINS
    from io import BytesIO
    from hashlib import sha256
    terminal = []
    for i,pin in enumerate(PINS):
        raw = (folder/f'plan-features-e1232-{i}.npz').read_bytes()
        require(sha256(raw).hexdigest()==pin,'Changed terminal scoring sample')
        with np.load(BytesIO(raw),allow_pickle=False) as z:
            terminal.append(z['terminal'])
    data = dict(data,terminal=np.concatenate(terminal))
    fit = temperature_projection(data,w,False)
    return dict(fit=fit,held=temperature_projection(data,w,True,fit['slope']))


def report(folder):
    import torch
    torch.set_num_threads(1)
    data,_ = sources(folder)
    train = sample(data,False)
    directions = bases(*train[:4])
    i,n,fit = projections(*train,directions)
    j,m,test = projections(*sample(data,True),directions)
    require(len(i)==286 and len(j)==144 and not set(i)&set(j),'Unexpected split')
    weight = np.random.default_rng(1233).multinomial(len(j),np.ones(len(j))/len(j),10000)
    result = {}
    for k,b in test.items():
        a = fit[k]
        scale = np.sqrt(np.mean((a/n)**2))
        require(np.isfinite(scale) and scale>0 and a.sum()>0,'Weak or malformed fit')
        resampled = (weight@b)/(weight@m)/scale
        result[k] = dict(scale=float(scale),fit=float(a.sum()/n.sum()/scale),
                         held=float(b.sum()/m.sum()/scale),
                         interval=np.quantile(resampled,[.025,.975]).tolist())
    return dict(signal=result, projection=projected(folder,data,directions['direct']))


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    print(json.dumps(report(**vars(cli.parse_args())),sort_keys=True,allow_nan=False))
