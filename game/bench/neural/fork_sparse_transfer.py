"""E1482. Do cheaper opening updates generalize over the next two Runner turns?

Use the authenticated E1336 and E1232 training archives, CPU Torch and
one BLAS thread. Fit only a local readout change, never a deployable policy.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
from checkpoint_window import require
import setup_free as archive

window = archive.trial
study = archive.study
ARMS = ('single','full','mass','random','distance')
PAIRS = (('mass','random'),('distance','random'),('mass','single'),
         ('distance','single'),('full','single'))
DRAWS = 16


def allocation(rows,rng):
    """Common synthetic live draws, including for the unpaired half of a batch."""
    p = np.array([m.p[m.a] for m in rows])
    n = len(rows)
    require(n >= 2 and ((p>0)&(p<1)).all(),'Missing choices')
    distance = np.array([m.p@((m.x-m.x[m.a])**2).sum(1) for m in rows])*p
    size = (5,DRAWS,n)
    first = rng.random(size) < p
    uniform = rng.random(size)
    def mask(score):
        order = np.argsort(-score,kind='stable',axis=-1)
        selected = np.zeros_like(score,dtype=bool)
        np.put_along_axis(selected,order[...,:n//2],True,axis=-1)
        return selected
    masks = [mask(p*(1-p)),mask(uniform),mask(distance)]
    require(all((x.sum(-1)==n//2).all() for x in masks),'Wrong half budget')
    return np.stack([first,np.broadcast_to(p,size),*[np.where(x,p,first) for x in masks]])


def fit(menus,slot,held):
    """Each suffix and allocation gets its own step scaled on the fitting openings."""
    train = [m for i,m in enumerate(menus) if i%3 != held and m is not None]
    weights = allocation(train,np.random.default_rng([1482,slot,held]))
    a,b,_ = (np.stack(z) for z in zip(*(study.terms(m) for m in train),strict=True))
    # E1336's B proposal differs from the policy conditioned on not-A.
    # terms already includes the importance correction once.
    delta = (a-b)[:,:,1].transpose(1,0,2)
    directions = weights@delta + b[:,:,1].sum(0)[:,None,:]
    require(directions.shape == (len(ARMS),5,DRAWS,192),'Wrong training dimensions')
    z = np.concatenate([m.x*np.sqrt(m.p[:,None]) for m in train])
    fisher = (z.T@z)/len(train)
    flat = directions.reshape(-1,192)
    square = np.einsum('ij,ij->i',flat@fisher,flat)
    require((square>0).all() and np.isfinite(square).all(),'Degenerate step')
    return flat*(study.RMS/np.sqrt(square))[:,None],len(train)


def score(games,menus,slot,held):
    moves,n = fit(menus,slot,held)
    scores = []
    scale = []
    peak = different = rows = 0
    for i,game in enumerate(games):
        if i%3 != held:
            continue
        turn,x,p,logged,chosen,_,residual = game
        ids = np.flatnonzero(turn <= max(window.STARTS)+1)
        ratios = np.ones((len(turn),len(moves)))
        for j in ids:
            ratios[j] = window.likelihood(p[j],x[j],chosen[j],moves)
        rows += len(ids)
        different += int((logged[ids]!=chosen[ids]).sum())
        # Average effects after scoring, never the readouts themselves.
        values = np.stack([window.integrate(turn,ratios,residual,t) for t in window.STARTS])
        require(np.isfinite(values).all(),'Nonfinite estimate')
        peak = max(peak,float(values[:,1].max()))
        means = values.mean(0).reshape(2,len(ARMS),5,DRAWS,len(window.NAMES))
        scores.append(means[0].mean(1))
        scale.append(means[1].mean((1,2)))
    return np.stack(scores),dict(peak=peak,different=different,rows=rows,
                                 weight=np.mean(scale,axis=0),fit=n)


def summarize(held,records):
    n = len(range(held,study.N,3))
    data = np.stack([r[0] for r in records])*100
    require(data.shape == (4,n,len(ARMS),DRAWS,len(window.NAMES)), 'Incomplete learners')
    weights = np.random.default_rng([1482,held]).multinomial(n,np.full(n,1/n),8000)
    fields = dict(zip(ARMS,data.transpose(2,0,1,3,4),strict=True))
    for a,b in PAIRS:
        fields[a+'_minus_'+b] = fields[a]-fields[b]
    def describe(x):
        v = x.mean(2)
        y = v.mean(0)
        return dict(pp=float(y.mean()),paired95=np.quantile(weights@y/n,[.025,.975]).tolist(),
                    by_policy=v.mean(1).tolist(),draw_sd=float(x.mean((0,1)).std(ddof=1)))
    def result(x):
        groups = dict(zip(window.NAMES,x.transpose(3,0,1,2),strict=True))
        groups['across'] = groups['both']-groups['turn']-groups['next']
        return {k:describe(v) for k,v in groups.items()}
    checks = [r[1] for r in records]
    mean = np.mean([c['weight'] for c in checks],axis=0)
    return dict(held=n,openings=sum(c['fit'] for c in checks),extra=sum(c['fit']//2 for c in checks),
                rows=sum(c['rows'] for c in checks),different=sum(c['different'] for c in checks),
                peak=max(c['peak'] for c in checks),weight=[float(mean.min()),float(mean.max())],
                effects={k:result(v) for k,v in fields.items()})


def report():
    folder = Path('.neural').resolve(strict=True)
    results = [[] for _ in range(3)]
    for slot,menus in enumerate(study.sustain(folder)):
        games = archive.observations(folder,slot,menus)
        require(len(games)==len(menus)==study.N,'Missing archived matches')
        for held,group in enumerate(results):
            group.append(score(games,menus,slot,held))
        print('Checked learner',slot,file=sys.stderr,flush=True)
    return [summarize(i,group) for i,group in enumerate(results)]


if __name__ == '__main__':
    print(json.dumps(report(),sort_keys=True,allow_nan=False))
