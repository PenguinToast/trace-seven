"""E1232. How much does CPU draw reconstruction affect plan memory?

Hold the fitted weights fixed. Substitute executed moves in the earlier
history, then also in the surrogate. Neither substitution identifies
the original GPU probabilities. No new model is fitted here.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
from plan_fit import conditional, prepare, require, segments, sources, start
from plan_field import FIT, read


def previous_mismatch(game,turn,chosen,logged):
    group,step = segments(game,turn)
    first = np.arange(len(game))-step.numpy()
    mismatch = chosen!=logged
    prefix = np.r_[0,mismatch.cumsum()]
    affected = (prefix[:-1]-prefix[first])>0
    return affected, dict(rows=len(group),mismatch=int(mismatch.sum()),affected=int(affected.sum()),
                          windows=int(group[-1])+1,with_mismatch=len(np.unique(group.numpy()[mismatch])))


def assess(w, batch, logged, affected):
    x,p,mask,draw,a,g,s = batch
    y = p.new_zeros(p.shape)
    y[mask] = .45*torch.tanh(x@w)
    d = y-(y*p).sum(1,keepdim=True)
    lhs = conditional(d,draw,g,s)
    rhs = conditional(d,logged,g,s)
    row = torch.arange(len(draw))
    require((p[row,logged]>0).all() and torch.equal(lhs[~affected],rhs[~affected]),
            'Invalid logged choice or noncausal history')
    def clipped(ratio, action):
        shift = ratio[row,action]-1
        return float(torch.minimum(shift*a,shift.clamp(-.2,.2)*a).mean())
    tv = (.5*p*(rhs-lhs).abs()).sum(1)
    return dict(draw=clipped(lhs,draw), earlier_only=clipped(rhs,draw), executed=clipped(rhs,logged),
                tv=float(tv.mean()),affected_tv=float(tv[affected].mean()))


def report(folder):
    torch.set_num_threads(1)
    data,_ = sources(folder)
    fit = read(folder/'plan-fit-e1232.json',FIT)
    w = torch.tensor(fit['w'],dtype=torch.float32)
    logged = []
    for i,pin in enumerate(fit['pins']):
        path = folder/f'plan-features-e1232-{i}.npz'
        require(sha256(path.read_bytes()).hexdigest()==pin,'Changed data')
        with np.load(path,allow_pickle=False) as f:
            logged.append(f['logged'])
    logged = np.concatenate(logged)
    affected,counts = previous_mismatch(data['game'],data['turn'],data['chosen'],logged)
    check = data['match']%3==0
    held = prepare(data,True)
    info = {}
    for name,weights in [('initial',start()),('check',w)]:
        result = assess(weights,held,torch.from_numpy(logged[check]),torch.from_numpy(affected[check]))
        require(result['draw']==fit[name]['objective'],'Different holdout')
        info[name] = result
    return dict(**counts,held=info)


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    print(json.dumps(report(**vars(cli.parse_args())),sort_keys=True,allow_nan=False))
