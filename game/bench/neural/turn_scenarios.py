"""E1225. Does the cheap two-path result survive changing the sample?

Compare choosing with a randomly assigned single scenario to averaging
two or four scenarios. Integrate scenario assignment exactly on the
sealed 2-world by 2-Corp crossing. Exclude no games from denominators.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
from turn_follow_score import decision, load, ROLES, FIELD, require
from turn_joint_pool import evidence, PINS
from turn_returns import regular
from turn_robust import families, resample, _summaries

CURRENT = 'a6d88b52e8e4613d405b24788f713559836d00c1ff69b16458ce342df6bf1f36'
# Scenario order is (world, Corp) 00, 01, 10, 11.
PARTITIONS = dict(single=((0,),(1,),(2,),(3,)), corp=((0,1),(2,3)),
                  world=((0,2),(1,3)), both=((0,3),(1,2)), cross=((0,1,2,3),))


def policy(d):
    require(len(d)==4,'Wrong scenario grid')
    if any(x is None for x in d):
        return dict.fromkeys(PARTITIONS,.5)
    def preference(x):
        return 1. if x>0 else 0. if x<0 else .5
    return {k:sum(preference(sum(d[i] for i in part)) for part in group)/len(group)
            for k,group in PARTITIONS.items()}


def observed(d,ends,cut=None):
    p = policy(d)
    z = [int(x['winner']=='runner') for x in ends]
    effects = {k:(q-.5)*(z[1]-z[0]) for k,q in p.items()}
    effects['single_vs_cross'] = effects['single']-effects['cross']
    for j,label in enumerate(('00','01','10','11')):
        effects[label] = (.5*np.sign(d[j])*(z[1]-z[0]) if None not in d else 0.)
    if cut is None:
        # E1223 used argmax. Verify those old scores before using a
        # fair coin on ties for *all* three panels in this sensitivity.
        effects['original'] = ((z[0]-z[1])/2 if None not in d and sum(d)==0
                               else effects['cross'])
    if cut is not None:
        z = [int(x['winner']=='runner') for x in cut]
        for k in ('single','cross'):
            effects[k+'_cut']=(p[k]-.5)*(z[1]-z[0])
    return effects


def prior(path,grid,study):
    for a,b,r,c,l,h in evidence(path,grid,study):
        root = a['root']
        m = str(root['moves'][0]) if root else '-1'
        d = [None]*4
        if root:
            def get(row,w):
                item,=[q for q in row['paths'] if str(q['end']['candidate'])==m and q['end']['world']==w]
                return item
            for w in (0,1):
                for opp in (0,1):
                    # Invert the swap of the Corp and Runner streams independently.
                    pair = [get({(0,0):a,(1,1):b,(1,0):r,(0,1):c}[w^i,w^opp],w) for i in (0,1)]
                    d[2*w+opp] = decision(pair)[1]
        yield a, observed(d,[l['actual'][m],h['actual'][m]])


def current(path,grid):
    columns = {k:load(path,grid,k)[0] for k in ROLES}
    for rows in zip(*columns.values(),strict=True):
        items = dict(zip(columns,rows,strict=True))
        a = items['wide0']
        d = [None]*4
        if a['root']:
            for w in (0,1):
                for opp in (0,1):
                    role = 'cross' if opp!=w else 'wide'
                    d[2*w+opp]=decision([items[role+str(i)]['paths'][w] for i in (0,1)])[1]
        yield a, observed(d,[items[k]['end'] for k in ('full0','full1')],
                         [items[k]['end'] for k in ('cut0','cut1')])


def report(path):
    keys = families()
    draws = resample(keys,draws=10000)
    samples = {}
    original = regular(path/'joint-e1223.json').read_bytes()
    require(sha256(original).hexdigest()=='2db57fa7df969e21c095f0347554875033785768f2c619cc8ad4c988a1a45467',
            'Changed original scores')
    for study,pin in {**PINS,1224:CURRENT}.items():
        filename = ('turn-follow' if study==1224 else 'turn-script')+f'-e{study}.json'
        raw = regular(path/filename).read_bytes()
        require(sha256(raw).hexdigest()==pin, 'Changed study')
        rows = []
        for g in 'ab':
            entries = current(path,g) if study==1224 else prior(path,g,study)
            for (a,v),(i,f) in zip(entries,((i,f) for i in range(144) for f in FIELD),strict=True):
                require(a['index']==i and a['corp']==f,'Different opening schedule')
                rows.append((i,f,v))
        samples[str(study)] = rows
        for name,foes in [('all',FIELD),('hard',FIELD[-1:]),('transfer',FIELD[:2])]:
            x = [v for i,f,v in rows if f in foes]
            if study==1224:
                reference = json.loads(raw)['panels'][name]['effects']
                require(all(abs(100*np.mean([v[k] for v in x])-reference[j]['pp'])<1e-9
                            for k,j in (('00','two'),('cross','cross'),('cross_cut','short'))),'Current contrasts changed')
            else:
                scores = json.loads(original)['original' if study==1219 else 'fresh'][name]['wins']
                require(sum(v['original'] for v in x)==scores['follow']-scores['sample'],'Original contrast changed')
    samples['all'] = [(i,f,{k:x for k,x in v.items() if k not in ('original','cross_cut','single_cut')})
                      for rows in samples.values() for i,f,v in rows]
    result = {}
    for study,rows in samples.items():
        result[study] = {}
        for key,foes in [('all',FIELD),('hard',FIELD[-1:]),('transfer',FIELD[:2])]:
            selected = [(i,v) for i,f,v in rows if f in foes]
            effects = {k:np.bincount([i for i,_ in selected],weights=[v[k] for _,v in selected])
                       /(len(selected)//144) for k in selected[0][1]}
            result[study][key] = _summaries(keys,draws,effects)
    return result


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('path',type=Path)
    print(json.dumps(report(cli.parse_args().path),sort_keys=True,allow_nan=False))
