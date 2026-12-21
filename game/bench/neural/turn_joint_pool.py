"""E1223. Combine two shuffles without double counting registrations.

Exploratory readouts use the same four real outcomes. Either rank at
one turn or hold the opening fixed before choosing a continuation. In
both cases real play follows the chosen draw stream for two turns.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_replication as fresh
import turn_script_score as trial
from turn_robust import families, resample, _summaries
from turn_script import regular, require


PINS = {1219:fresh.INITIAL,1222:'cafebac00786eb8e28f477dd0c8a2f86e88725fc5dd660aa865a7598bf2d35cf'}
NAMES = (*trial.ARMS,'early','follow')
CONTRASTS = ((0,1),(0,2),(2,1),(0,3),(0,4),(5,3),(0,5))


def evidence(path, grid, trial_id):
    if trial_id == 1219:
        base,_ = trial.proof(path,grid,'runner')
        def load(role):
            return trial.cells(path,grid,role,base)[0]
    else:
        folder = path/fresh.NAME
        base,_,_ = fresh.files(folder,grid,'diagonal',None)
        def load(role):
            return fresh.files(folder,grid,role,base)[0]
    return zip(base,*(load(role) for role in fresh.ROLES[1:]),strict=True)


def choices(a,b,r,c):
    """Independent join on Runner stream. Within each stream keep both worlds
    crossed with both simulated Corp draws, before inspecting real outcomes.
    """
    if not a['root']:
        return None
    values = np.zeros((2,2,2))
    for i,m in enumerate(a['root']['moves']):
        for p in (0,1):
            for row,w in ((a,p),(b,1-p),(r,1-p),(c,p)):
                q, = [q for q in row['paths'] if q['end']['candidate']==m and q['end']['world']==w]
                end = q['end']
                if end['kind']=='invalid':
                    return None
                for h,k in enumerate(('one','two')):
                    if k in q:
                        v = q[k]['value']
                    elif end['kind']=='terminal':
                        require(end['winner'] in ('corp','runner'), 'Unknown winner')
                        v = 1. if end['winner']=='runner' else -1.
                    else:
                        return None
                    require(-1 <= v <= 1, 'Bad prediction')
                    values[h,i,p] += v/4
    return values


def outcomes(t,z):
    if t is None:
        return [z[0].mean()]*len(NAMES)
    first = int(t[1].mean(1).argmax())
    i,p = divmod(int(t[1].argmax()),2)
    early = divmod(int(t[0].argmax()),2)
    follow = int(t[1,0].argmax())
    return [z[i,p],z[first].mean(),z[i].mean(),z[0].mean(),z[early],z[0,follow]]


def join(path):
    data = np.full((2,2,3,144,len(NAMES)),np.nan)
    caps, missed = [], []
    for k,(which,pin) in enumerate(PINS.items()):
        raw = regular(path/f'turn-script-e{which}.json').read_bytes()
        require(sha256(raw).hexdigest()==pin,'Different standalone study')
        base = json.loads(raw)['panels']
        for g,grid in enumerate('ab'):
            for a,b,r,c,l,h in evidence(path,grid,which):
                ref = (which,grid,a['corp'],a['index'])
                t = choices(a,b,r,c)
                z = np.zeros((2,2))
                if not a['root']:
                    require(l['actual']==h['actual'], 'Changed no-root result')
                    z[:] = float(l['actual']['-1']['winner']=='runner')
                else:
                    if t is None:
                        missed.append(ref)
                    for i,m in enumerate(a['root']['moves']):
                        for p,row in enumerate((l,h)):
                            event = row['actual'][str(m)]
                            if event['winner'] is None:
                                caps.append([*ref,m,p])
                            z[i,p] = float(event['winner']=='runner')
                data[k,g,trial.FIELD.index(a['corp']),a['index']] = outcomes(t,z)
        require(np.isfinite(data[k]).all(), 'Missing registration')
        for f,foe in enumerate(trial.FIELD):
            require(data[k,:,f,:,:4].sum((0,1)).tolist()==
                    [base[foe]['arms'][a]['win'] for a in trial.ARMS], 'Changed outcome')
    return data,caps,missed


def evaluate(data):
    # Collapse all included repeats of a registration before resampling.
    keys = families()
    draws = resample(keys,draws=10000)
    result = {}
    for key,foes in [('all',[0,1,2]),('transfer',[0,1]),('hard',[2])]:
        x = np.take(data,foes,axis=2)
        v = x.mean((0,1,2))
        d = {NAMES[i]+'_vs_'+NAMES[j]:v[:,i]-v[:,j] for i,j in CONTRASTS}
        result[key] = dict(games=x.size//len(NAMES),wins=dict(zip(NAMES,x.sum((0,1,2,3)).tolist())),
                           differences=_summaries(keys,draws,d))
    return result


def report(path):
    data,caps,missing = join(path)
    return dict(caps=caps,missing=missing,combined=evaluate(data),
                original=evaluate(data[:1]),fresh=evaluate(data[1:]))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('path',type=Path)
    print(json.dumps(report(cli.parse_args().path),sort_keys=True,allow_nan=False))
