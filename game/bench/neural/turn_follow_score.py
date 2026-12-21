"""E1224. Measure prospective continuation selection at fixed and reduced budgets."""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
from turn_follow import FIELD, ROLES, identity, config, validate, require
from turn_returns import read, regular
from turn_robust import families, resample, _summaries


# Pair both Runner streams on each scenario. First two scenarios are
# identical for the two eight-path designs.
BASE = (('wide',0), ('wide',1))
DESIGNS = dict(cross=(*BASE,('cross',0),('cross',1)),
               wide=(*BASE,('wide',2),('wide',3)), four=BASE, two=BASE[:1])


def decision(paths):
    """Choose using only simulated continuations. Return probability of plan 1."""
    values = []
    for path in paths:
        end = path['end']
        if end['kind']=='invalid':
            return .5,None
        if end['kind']=='terminal':
            require(end['winner'] in ('runner','corp'),'Unknown terminal')
            values.append(1 if end['winner']=='runner' else -1)
        else:
            require(end['kind']=='horizon' and 'two' in path and
                    -1<=path['two']['value']<=1,'Unknown forecast')
            values.append(path['two']['value'])
    require(len(values) in (2,4,8),'Incomplete forecast')
    d = sum(values[1::2])-sum(values[::2])
    return (1. if d>0 else 0. if d<0 else .5),d/len(values)


def forecasts(inputs):
    """No actual actions after the root or terminal results are inputs."""
    require(set(inputs)=={'wide0','wide1','cross0','cross1'},'Wrong forecasts')
    result = {}
    for name,cells in DESIGNS.items():
        paths = [inputs[role+str(i)][w] for role,w in cells for i in (0,1)]
        p,delta = decision(paths)
        result[name] = dict(p=p,delta=delta,rows=sum(path['rows'] for path in paths))
    return result


def effects(picks,likely,wins,caps):
    # Weights on Full 0/1 and Cut 0/1. Compute differences before
    # bounding unknown winners so a repeated cap cancels exactly.
    def mix(x,cut=False):
        return np.array([0,0,1-x,x] if cut else [1-x,x,0,0],dtype=float)
    arms = {name:mix(picks[name]['p']) for name in DESIGNS}
    arms.update(sample=mix(.5), cut=mix(picks['cross']['p'],True),
                cut_sample=mix(.5,True), likely=mix(likely,True))
    comparisons = {name:arms[name]-arms['sample'] for name in DESIGNS}
    comparisons.update(short=arms['cut']-arms['cut_sample'],
                       likely=arms['likely']-arms['cut_sample'], short_vs_likely=arms['cut']-arms['likely'])
    comparisons['persistence'] = comparisons['cross']-comparisons['short']
    for name in ('wide','four','two'):
        comparisons[name+'_vs_cross'] = arms[name]-arms['cross']
    require(np.allclose([v.sum() for v in comparisons.values()],0.),'Nonzero common weight')
    return dict(wins={k:float(v@wins) for k,v in arms.items()},
                changes={k:float(v@wins) for k,v in comparisons.items()},
                limits={k:[float(v@wins+np.minimum(v,0)@caps),float(v@wins+np.maximum(v,0)@caps)]
                        for k,v in comparisons.items()})


def game(row):
    ref = row['wide0']
    root = ref['root']
    require(all(all(r[k]==ref[k] for k in ('turn','index','corp','root','prefix_rows'))
                for r in row.values()), 'Unequal opening')
    sources = {role:r for role,r in row.items() if role.startswith(('wide','cross'))}
    require(len(set(r['trace'] for r in sources.values()))==1,'Changed simulated prefix')
    if root:
        picks = forecasts({role:r['paths'] for role,r in sources.items()})
    else:
        require(len(set(r['trace'] for r in row.values()))==1
                and all(r['end']==ref['end'] for r in row.values()),'Different no-root game')
        picks = {k:dict(p=.5,delta=None,rows=0) for k in DESIGNS}

    real = [row[k] for k in ('full0','full1','cut0','cut1')]
    first = real[0]['first']
    require(all(r['first']==first for r in real),'Mismatch before the first different choice')
    if first:
        a,b = first['actions']
        x,y = first['logp']
        require(root and a!=b and first['turn']>=ref['turn'] and
                all(root['step']<first['step']<=r['end']['steps'] for r in real)
                and np.isfinite([x,y]).all() and max(x,y)<=0, 'Invalid disagreement')
        likely = 1. if y>x else 0. if y<x else .5
    else:
        require(all(r['end']==real[0]['end'] and r['trace']==real[0]['trace'] for r in real),
                'Different results without disagreement')
        likely = .5
    wins = np.array([r['end']['winner']=='runner' for r in real],dtype=float)
    caps = np.array([r['end']['kind']!='terminal' for r in real],dtype=float)
    return dict(index=ref['index'],corp=ref['corp'],root=bool(root),turn=ref['turn'],
                disagreed=first is not None,main=bool(first and first['main']),
                within=bool(first and first['turn']==ref['turn']),picks=picks,
                caps=int(caps.sum()),rows=ref['prefix_rows']+sum(r['actual_rows'] for r in real[:2])/2,
                **effects(picks,likely,wins,caps))


def panel(data,keys,draws):
    ids = [r['index'] for r in data]
    n = len(data)
    require(n>0 and np.array_equal(np.bincount(ids),np.full(144,n//144)), 'Incomplete pairings')
    changes = {k:np.bincount(ids,weights=[r['changes'][k] for r in data])/(n//144)
               for k in data[0]['changes']}
    estimates = _summaries(keys,draws,changes)
    for k,d in estimates.items():
        d['cap_bounds'] = (100*np.mean([r['limits'][k] for r in data],axis=0)).tolist()
    return dict(games=n,counts={k:sum(r[k] for r in data) for k in
                ('root','disagreed','within','main','caps','rows')},
                arms={k:sum(r['wins'][k] for r in data) for k in data[0]['wins']},
                budgets={k:dict(rows=sum(r['picks'][k]['rows'] for r in data),
                           usable=sum(r['picks'][k]['delta'] is not None for r in data),
                           selected=sum(r['picks'][k]['p']!=.5 for r in data))
                         for k in DESIGNS}, effects=estimates)


def load(path,grid,role):
    spec = identity(path,grid,role)
    folder = path/f'turn-follow-e1224-{grid}-{role}'
    raw = regular(folder/'complete.json').read_bytes()
    receipt = json.loads(raw)
    require(receipt['spec']==spec and set(receipt['files'])=={f'{i}.json' for i in range(0,144,16)},
            'Unknown worker or missing batch')
    data,counts = [],Counter()
    for i in range(0,144,16):
        name = f'{i}.json'
        rows = read(folder/name,receipt['files'][name])
        counts.update(validate(rows,config(spec,i)))
        data.extend(rows)
    require(counts==Counter(receipt['counts']),'Incomplete input counts')
    return data,dict(sha256=sha256(raw).hexdigest(),rows=counts,seconds=receipt['seconds'])


def report(path):
    evidence,data = {},[]
    for g in 'ab':
        cols = {}
        for role in ROLES:
            cols[role],evidence[g+role] = load(path,g,role)
        for rows in zip(*cols.values(),strict=True):
            data.append(dict(grid=g,**game(dict(zip(cols,rows,strict=True)))))
    keys = families()
    draws = resample(keys,draws=10000)
    fields = [('all','ab',FIELD),('transfer','ab',FIELD[:2]),*((f,'ab',[f]) for f in FIELD),
              ('a','a',FIELD),('b','b',FIELD)]
    return dict(evidence=evidence,panels={k:panel([r for r in data if r['grid'] in grids
                          and r['corp'] in foes],keys,draws) for k,grids,foes in fields})


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('path',type=Path)
    print(json.dumps(report(cli.parse_args().path),sort_keys=True,allow_nan=False))
