"""Recheck and score the E1231 whole-menu paired decision experiment."""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from turn_horizon import FIELD
from turn_paired import observed
from turn_precision import summarize
from turn_shift import ARMS, PINS, code, pair, proof


def effects(tv, values):
    require(0 <= tv <= 1 and len(values)==len(ARMS) and
            all(len(y)==2 and all(x in (0,1) for x in y) for y in values), 'Invalid treatment')
    p, a, b = [100*tv*(new-old) for old,new in values]
    return dict(tv=tv, parent=p, one=a, two=b, one_parent=a-p, two_parent=b-p, two_one=b-a)


def validate(grid, r, i, arms):
    fork = arms[0]['fork']
    require(len(arms)==3 and all(x['fork']==fork for x in arms) and
            bool(r['root']) == bool(fork), 'Unmatched forks')
    if not fork:
        require(all(x['ends']==[r['live']] and observed(r['live']) for x in arms), 'Missing live game')
        return effects(0, [(0,0)]*3), dict(played=3, caps=3*int(r['live']['winner'] is None))
    root, obs = r['root'],r['observer']
    p,q = fork['p'],fork['q']
    require(fork['prefix']==r['prefix'] and len(p)==len(q)==root['count'] and
            all(np.allclose([probs[m] for m in root['moves']],meta['probs'],rtol=2e-6,atol=1e-9)
                and max(probs)==probs[meta['greedy']] for probs,meta in [(p,root),(q,obs)]),
            'Root evidence changed')
    tv, moves = pair(p,q,(grid,r['index'],r['corp'],r['turn']))
    require(tv==fork['tv'] and moves==fork['moves'] and len(set(moves))==2, 'Changed draw')
    wins = []
    caps = 0
    for arm in arms:
        ends = arm['ends']
        require(len(ends)==2 and all(observed(e) and e['candidate']==m and e['i']==i and
                e['branch']=='actual' and e['world']==-1 for e,m in zip(ends,moves)), 'Changed outcome')
        wins.append([int(e['winner']=='runner') for e in ends])
        caps += sum(e['winner'] is None for e in ends)
    return effects(tv,wins), dict(played=6, roots=1, outside=int(not set(moves)<=set(root['moves'])),
                                  caps=caps, cap_bound=100*tv*caps)


def report(folder):
    pooled, hashes = [], {}
    counts = Counter()
    checks = code()
    for grid in PINS:
        refs = proof(folder,grid)['rows']
        require(len(refs)==432, 'Invalid grid')
        for shard in range(3):
            raw = (folder/f'turn-shift-e1231-{grid}-{shard}.json').read_bytes()
            hashes[grid+str(shard)] = sha256(raw).hexdigest()
            data = json.loads(raw)
            require(data['grid']==grid and data['shard']==shard and data['pin']==PINS[grid] and
                    data['code']==checks and len(data['batches'])==3, 'Wrong shard')
            for start, batch in zip(range(shard*48,432,144),data['batches'],strict=True):
                require(set(batch)==set(ARMS) and all(len(x['rows'])==48 for x in batch.values()),
                        'Incomplete block')
                uses = [batch[k]['count'].get('later',0) for k in ARMS]
                require(uses[0]==0 and 0<uses[1]<=uses[2], 'Wrong follow-through')
                counts.update(dict(zip(ARMS,uses)))
                for i,r in enumerate(refs[start:start+48]):
                    v, n = validate(grid,r,i,[batch[k]['rows'][i] for k in ARMS])
                    counts.update(n)
                    pooled.append((r['index'],r['corp'],v))
    require(len(pooled)==864 and counts['roots']==817 and counts['played']==5043,
            'Lost development games')
    panels = {k:summarize([(i,v) for i,f,v in pooled if f in foes]) for k,foes in
              [('all',FIELD), ('transfer',FIELD[:2]), *((f,(f,)) for f in FIELD)]}
    require(all(p['openings']==144 for p in panels.values()), 'Missing registrations')
    return dict(hashes=hashes, counts=counts, panels=panels)


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    print(json.dumps(report(**vars(cli.parse_args())),sort_keys=True,allow_nan=False))
