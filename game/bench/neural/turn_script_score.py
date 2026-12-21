"""E1219. Joint two-turn choice vs selecting only the opening move.

All policies are fixed before loading any of the four real outcomes.
Each root and policy combination yields one actual continuation. Compare
a random stream by integrating its fair coin, never with extra games.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from turn_horizon import FIELD, TURNS
from turn_repeat_score import CROSSED
from turn_script import ROLES, proof, regular, require, validate
from turn_returns import read

# World w uses seat stream w xor flip. In order these are the old diagonal,
# the old double swap, the Runner-only swap and the Corp-only swap.
FLIPS = ((0,0), (1,1), (1,0), (0,1))
ARMS = ('joint','first','same','sample')
N = 144


def rank(values):
    j,s = max(((i,r) for i in range(2) for r in range(2)),key=lambda k: values[k[0]][k[1]])
    first = int(sum(values[1]) > sum(values[0]))
    return dict(joint=j,stream=s,first=first,values=values)


def stability(table):
    """Select with one (world, Corp draw) pair, score with each of the four.

    Examine joint minus first-only, follow-up on a fixed opening and first-only
    minus unaided. Signed value gaps are twice the predicted probability gaps.
    """
    contrasts = {}
    for x,y,name in ((0,0,'same'),(0,1,'new_corp'),(1,0,'new_world'),(1,1,'both')):
        change = np.zeros(3)
        for w,c in ((0,0),(0,1),(1,0),(1,1)):
            pick = rank([[table[i,r,w,c] for r in range(2)] for i in range(2)])
            j,s,f = (pick[k] for k in ('joint','stream','first'))
            q = [[table[i,r,w^x,c^y] for r in range(2)] for i in range(2)]
            first = sum(q[f])/2
            change += np.array([q[j][s]-first, q[j][s]-sum(q[j])/2, first-sum(q[0])/2])/8
        contrasts[name] = change
    return contrasts


def sensitivity(data):
    from turn_robust import families, resample, _summaries
    keys = families()
    draws = resample(keys, draws=10000)
    panels = {}
    for group,foes in [('all',FIELD),('transfer',FIELD[:2]),('hard',FIELD[-1:])]:
        positions = [r for r in data if r['corp'] in foes]
        effects = {}
        for a,b in [('joint','first'),('joint','same'),('same','first'),('joint','sample')]:
            x = [r['scores'][a]['win']-r['scores'][b]['win'] for r in positions]
            effects[a+'_vs_'+b] = np.bincount([r['index'] for r in positions],weights=x)/(2*len(foes))
        panels[group] = _summaries(keys,draws,effects)
    return panels


def stress(data):
    """Bootstrap value gaps conditional on the same physical registration."""
    names = ('same','new_corp','new_world','both')
    results = np.zeros((N,4,3))
    for row in data:
        if row['choice']:
            results[row['index']] += np.stack([row['choice']['stability'][k] for k in names])
    weights = np.random.default_rng(1220).multinomial(N,np.full(N,1./N),10000)
    values = 100*results.sum(axis=0)/len(data)
    draws = 100*(weights@results.reshape(N,-1)).reshape(-1,4,3)/len(data)
    return {k:dict(mean=values[i].tolist(),interval95=np.quantile(draws[:,i],[.025,.975],axis=0).T.tolist())
            for i,k in enumerate(names)}


def choose(root, sources):
    """Return two-turn signed values indexed by proposal then Runner stream."""
    if not root:
        require(len(sources) == 4 and not any(sources), 'Unexpected paths')
        return None
    moves = root['moves']
    require(len(set(moves)) == len(moves) == 2, 'Bad proposals')
    table = {}
    for (x,y), paths in zip(FLIPS,sources,strict=True):
        for path in paths:
            e = path['end']
            w,a = e['world'],e['candidate']
            require(e['branch'] == 'sample' and w in (0,1) and a in moves, 'Unexpected world')
            k = moves.index(a),w^x,w,w^y
            require(k not in table, 'Duplicate forecast')
            if e['kind'] == 'terminal':
                require(e['winner'] in ('runner','corp'), 'Bad terminal')
                value = 1. if e['winner']=='runner' else -1.
            elif e['kind'] == 'horizon' and 'two' in path:
                value = path['two']['value']
                require(-1 <= value <= 1, 'Invalid horizon value')
            else:
                require(e['kind'] in ('invalid','horizon'), 'Unexpected horizon')
                value = None
            table[k] = value
    require(len(table) == 16, 'Missing forecast')
    if None in table.values():
        return None
    estimates = [[sum(table[i,r,w,c] for w in range(2) for c in range(2))/4
                  for r in range(2)] for i in range(2)]
    return dict(**rank(estimates),stability=stability(table))


def score(root, choice, outcomes):
    """Four decisions from one 2-by-2 response table, or the locked fallback."""
    moves = root['moves'] if root else [-1]
    require(len(outcomes) == 2 and all(set(o['actual']) == set(map(str,moves)) for o in outcomes),
            'Incomplete real cells')
    if not root:
        require(choice is None and outcomes[0]['actual']==outcomes[1]['actual'],'Different live game')
    sample = [(0,0),(0,1)]
    arms = dict.fromkeys(ARMS,sample)
    if choice:
        j,r,f = (choice[k] for k in ('joint','stream','first'))
        arms.update(joint=[(j,r)], first=[(f,0),(f,1)], same=[(j,0),(j,1)])
    results = {}
    for arm, keys in arms.items():
        def avg(fn):
            return sum(fn(i,r,str(moves[i])) for i,r in keys)/len(keys)
        results[arm] = dict(
            win=avg(lambda i,r,k: outcomes[r]['actual'][k]['winner']=='runner'),
            cap=avg(lambda i,r,k: outcomes[r]['actual'][k]['kind']!='terminal'),
            later=avg(lambda i,r,k: outcomes[r]['later_main'][k]),
            predicted=avg(lambda i,r,k: (1+choice['values'][i][r])/2 if choice else 0.))
    return results


def panel(rows):
    require(len(rows) % N == 0 and len(rows)>0 and np.array_equal(
            np.bincount([r['index'] for r in rows]),np.full(N,len(rows)//N)), 'Incomplete field')
    arms = {a: {k: sum(row['scores'][a][k] for row in rows) for k in ('win','cap','later')} for a in ARMS}
    picks = [row['choice'] for row in rows if row['choice']]
    weights = np.random.default_rng(1219).multinomial(N,np.full(N,1./N),10000)
    effects = {}
    for a,b in [('joint','first'),('joint','same'),('same','first'),('joint','sample'),('first','sample')]:
        def diff(row,k):
            return row['scores'][a][k]-row['scores'][b][k]
        deltas = np.array([diff(row,'win') for row in rows])
        sums = np.bincount([r['index'] for r in rows],weights=deltas,minlength=N)
        n = len(rows)
        effects[a+'_vs_'+b] = dict(
            points=100*sums.sum()/n, interval95=np.quantile(100*(weights@sums)/n,[.025,.975]).tolist(),
            gain=float(deltas[deltas>0].sum()), loss=float(-deltas[deltas<0].sum()),
            cap_bounds=[100*(sums.sum()-arms[b]['cap'])/n,100*(sums.sum()+arms[a]['cap'])/n],
            predicted=100*sum(diff(row,'predicted') for row in rows)/n)
    return dict(games=len(rows), roots=sum(row['root'] for row in rows), usable=len(picks),
                changed_first=sum(p['joint']!=p['first'] for p in picks),
                alternative=sum(p['joint'] for p in picks), stream_one=sum(p['stream'] for p in picks),
                arms=arms,effects=effects)


def cells(path, grid, role, refs):
    simulated = role in ROLES[:2]
    old = role == 'both'
    folder = path/(f'turn-factor-e1204-{grid}' if old else f'turn-script-e1219-{grid}-{role}')
    raw = regular(folder/('result.json' if old else 'complete.json')).read_bytes()
    pin = sha256(raw).hexdigest()
    meta = json.loads(raw)
    if old:
        require(pin==CROSSED[grid], 'Wrong E1204 inputs')
    else:
        require(proof(path, grid, role)[1]==meta['spec'], 'Wrong collector')
    names = [f'{i}.json' for i in range(0,N,16)]
    require(set(names)==set(meta['files']), 'Bad batch schedule')
    result = []
    for i,name in enumerate(names):
        rows = read(folder/name,meta['files'][name])
        validate(rows,refs[48*i:48*i+48],old or simulated)
        result.extend(rows)
    return result,pin,meta['rows' if old else 'counts']


def report(path, *, reference=proof, source=cells):
    data, evidence = [], {}
    for g in 'ab':
        refs,_ = reference(path,g,'runner')
        require([(r['index'],r['corp'],r['turn']) for r in refs] ==
                [(i,f,TURNS[(i+int(g=='b'))%2]) for i in range(N) for f in FIELD], 'Different schedule')
        evidence[g] = {}
        def load(role):
            rows,pin,counts = source(path,g,role,refs)
            evidence[g][role] = dict(sha256=pin,counts=counts)
            return rows
        simulations = [refs,load('both'),load('runner'),load('corp')]
        decisions = [choose(group[0]['root'],[x['paths'] for x in group])
                     for group in zip(*simulations,strict=True)]
        lives = [load('zero'),load('one')]
        for r,pick,x,y in zip(refs,decisions,*lives,strict=True):
            data.append(dict(index=r['index'],grid=g,corp=r['corp'],turn=r['turn'],
                             root=bool(r['root']),choice=pick,scores=score(r['root'],pick,[x,y])))
    fields = [('all','ab',FIELD), ('transfer','ab',FIELD[:2]), *((f,'ab',[f]) for f in FIELD),
              ('a','a',FIELD), ('b','b',FIELD)]
    return dict(evidence=evidence,stress=stress(data),families=sensitivity(data),panels={k:panel([r for r in data if r['grid'] in grids and r['corp'] in foes])
                                        for k,grids,foes in fields})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('path',type=Path)
    print(json.dumps(report(cli.parse_args().path),sort_keys=True,allow_nan=False))
