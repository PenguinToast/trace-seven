"""E1492. Does predicting the next round's menu improve action values?

Run turn_menu_future.py from the E1458 CPU environment. Fit only on
ordinary play. The five actual branch continuations supply outcomes only.
"""
from collections import defaultdict
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch
from torch import nn

sys.path.insert(0,str(Path(__file__).resolve().parent))
from turn_policy_fit import SEEDS, N, require, menu, source

ARMS = ('value','same','next','shuffled')
PAIRS = (('next','value'),('next','same'),('next','shuffled'))
SIZES = (68420,67957,67255)


def windows(game,turn,fit,seed):
    """Two later mains on the same trajectory. Never cross a deal or skip a round."""
    require(game.ndim==1 and len(game) and game.shape==turn.shape
            and (np.diff(game.astype(int))>=0).all() and (turn>0).all()
            and ((game[1:]>game[:-1])|(turn[1:]>=turn[:-1])).all()
            and np.array_equal(np.unique(fit),fit) and len(fit)
            and fit[0]>=0 and fit[-1]<len(game),'Unordered games')
    batches = defaultdict(list)
    allowed = np.zeros(len(game),bool)
    allowed[fit] = True
    require((allowed[1:][game[1:]==game[:-1]]==allowed[:-1][game[1:]==game[:-1]]).all(),
            'Split a game across folds')
    starts = np.flatnonzero(np.r_[True,(game[1:]!=game[:-1])|(turn[1:]!=turn[:-1])])
    for lo,hi in zip(starts[:-1],starts[1:],strict=True):
        if not allowed[lo] or game[lo]!=game[hi] or turn[hi]!=int(turn[lo])+1:
            continue
        # Use exactly the same positions for every auxiliary, including
        # the negative control. Exclude singletons from the auxiliary only.
        for i in range(lo,hi-1):
            batches[int(game[i])//N,int(turn[i]),i-lo].append((i,hi))
    pairs = []
    rng = np.random.default_rng(seed+1)
    for key,items in sorted(batches.items()):
        if len(items)<2:
            continue
        rng.shuffle(items)
        for (i,j),(_,k) in zip(items,items[1:]+items[:1],strict=True):
            require(game[i]!=game[k] and game[i]//N==game[k]//N and turn[j]==turn[k],
                    'Shuffled outside the stratum')
            pairs.append((i,i+1,j,k))
    require(pairs,'No matched futures')
    index = np.array(sorted(pairs),dtype=np.int64).T
    require(allowed[index].all() and len(set(index[0]))==len(pairs),'Different target support')
    return index


def labels(data,fit,seed):
    ix = windows(data['game'],data['turn'],fit,seed)
    pos = torch.from_numpy(np.searchsorted(fit,ix[0]))
    mu = data['mean']
    def target(after):
        d = mu[after]-mu[ix[0]]
        centered = d-d.mean(0)
        scale = centered.square().mean().sqrt()
        require(torch.isfinite(scale) and scale>0,'Degenerate target')
        return centered/scale
    return pos,dict(zip(ARMS[1:],map(target,ix[1:]),strict=True))


class Forecast(menu.Context):
    def __init__(self,counts):
        super().__init__(192+menu.WIDTH,counts)
        self.future = nn.Linear(32,192)
        nn.init.zeros_(self.future.weight)
        nn.init.zeros_(self.future.bias)


def train(data,query,fit,held,arm,seed,targets):
    require(arm in ARMS,'Unknown comparison')
    torch.manual_seed(seed)
    bins = menu.atoms.encode(data['two'][fit])
    net = Forecast(bins.sum(0))
    optimizer = torch.optim.AdamW(net.parameters(),lr=.002)
    order = torch.Generator().manual_seed(seed+2)
    selected,table = targets
    mask = torch.full((len(fit),),-1,dtype=torch.long)
    mask[selected] = torch.arange(len(selected))
    for _ in range(3):
        for pos in torch.randperm(len(fit),generator=order).split(256):
            rows = fit[pos.numpy()]
            hidden = net.hidden(data['x'][rows],data['mean'][rows])
            loss = -(bins[pos]*net.output(hidden).log_softmax(-1)).sum(-1).mean()
            if arm!='value':
                ix = mask[pos]
                live = ix>=0
                if live.any():
                    error = net.future(hidden[live])-table[arm][ix[live]]
                    loss = loss+error.square().mean()
            optimizer.zero_grad(set_to_none=True)
            loss.backward()
            optimizer.step()
    with torch.no_grad():
        logits = net(query['x'][held],query['mean'][held])
        values = logits.softmax(-1).double() @ menu.atoms.SUPPORT.double()
        require(torch.isfinite(values).all(),'Invalid values')
        return ((values[:,0]-values[:,1])/2).numpy()


def summarize(ids,wins,predictions,*,arms=ARMS,pairs=PAIRS,seed=1492):
    require(ids.ndim==1 and len(ids)==1675 and np.array_equal(ids,np.unique(ids))
            and ids[0]>=0 and ids[-1]<4*N and wins.shape==(5,len(ids))
            and np.isin(wins,[-1,0,1]).all() and set(predictions)==set(arms),'Incomplete paired data')
    # A minus B is observed. Retain A on ties and all 45 absent proposals.
    moved = {}
    for arm,z in predictions.items():
        require(z.shape==(len(SEEDS),len(ids)) and np.isfinite(z).all(),'Incomplete predictions')
        moved[arm] = z.mean(0)<0
    scores = {}
    for arm,chosen in moved.items():
        x = np.zeros((4*N,5))
        x[ids] = -100.*chosen[:,None]*wins.T
        scores[arm] = x.reshape(4,N,5)
    rng = np.random.default_rng(seed)
    draws = np.zeros((10000,N),dtype=np.int16)
    for fold in range(3):
        n = len(range(fold,N,3))
        draws[:,fold::3] = rng.multinomial(n,np.full(n,1/n),size=len(draws))
    contrasts,errors = {},[]
    for a,b in pairs:
        gap = scores[a]-scores[b]
        estimate = float(gap.mean())
        bootstrap = (draws@gap.mean((0,2)))/N
        errors.append(np.abs(bootstrap-estimate))
        contrasts[a+'-'+b] = dict(pp=estimate,by_fold=[float(gap[:,i::3].mean()) for i in range(3)],
             by_learner=gap.mean((1,2)).tolist(),by_continuation=gap.mean((0,1)).tolist(),
             switches=int(np.count_nonzero(moved[a]!=moved[b])))
    margin = float(np.quantile(np.max(errors,axis=0),.95))
    for v in contrasts.values():
        v['joint_95'] = [v['pp']-margin,v['pp']+margin]
    return dict(games=4*N,eligible=len(ids),vs_favorite={k:float(v.mean()) for k,v in scores.items()},
                contrasts=contrasts)


def report(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES')=='-1' and not torch.cuda.is_available(),'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    data,layout,mismatch = source.training(folder)
    q = source.paired(folder,layout)
    ids = q['ids']
    require(np.array_equal(data['game']%N,data['match']%N),'Wrong registration map')
    predictions = {arm:np.full((len(SEEDS),len(ids)),np.nan) for arm in ARMS}
    sizes = []
    for fold in range(3):
        fit = np.flatnonzero(data['match']%3!=fold)
        held = np.flatnonzero(ids%N%3==fold)
        require(len(fit)==SIZES[fold] and len(held)==(557,553,565)[fold],'Different held field')
        for slot,seed in enumerate(SEEDS):
            targets = labels(data,fit,seed)
            if not slot:
                sizes.append(len(targets[0]))
            require(sizes[-1]==len(targets[0]),'Different masks')
            for arm in ARMS:
                predictions[arm][slot,held] = train(data,q,fit,held,arm,seed,targets)
            print('Verified',fold,seed,sizes[-1],file=sys.stderr,flush=True)
    return dict(seeds=SEEDS,auxiliary_fit=sizes,mismatch=mismatch,**summarize(ids,q['wins'],predictions))


if __name__=='__main__':
    print(json.dumps(report(Path('.neural').resolve()),sort_keys=True,allow_nan=False))
