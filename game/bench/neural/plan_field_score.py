"""E1232. Verify all fresh matches and score complete Runner policies."""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
from plan_field import (ARMS, FIELD, ORIGINS, SHARDS, identity, jobs, offsets, read,
                        regular, require, validate)
from turn_robust import families, resample, _summaries


def collect(folder):
    results, receipts = {},{}
    for origin in ORIGINS:
        spec = identity(folder,origin)
        for shard in range(SHARDS):
            path = folder/f'plan-field-e1232-{origin}-{shard}'
            raw = regular(path/'complete.json').read_bytes()
            data = json.loads(raw)
            require(data['spec']==spec and data['seconds']>0 and
                    set(data['files'])=={f'{i}.json' for i in offsets(shard)},'Unexpected field')
            n = 0
            for offset in offsets(shard):
                file = f'{offset}.json'
                batch = read(path/file,data['files'][file])
                n += validate(batch,jobs(spec['seed'],offset))
                for row in batch:
                    key = (row['index'],origin,row['corp'],row['arm'])
                    require(key not in results,'Duplicate game')
                    results[key] = row
            require(data['total']==n,'Missing decisions')
            receipts[f'{origin}-{shard}'] = dict(rows=n,sha=sha256(raw).hexdigest(),seconds=data['seconds'])
    require(len(results)==144*len(ORIGINS)*len(FIELD)*len(ARMS),'Incomplete grid')
    return results,receipts


def report(folder):
    results,receipts = collect(folder)
    keys = families()
    draws = resample(keys,draws=10000)
    panels = {}
    for name,origins,rivals in [('all',ORIGINS,FIELD),('transfer',ORIGINS,FIELD[:2]),
                                *((f,ORIGINS,[f]) for f in FIELD),*((g,[g],FIELD) for g in ORIGINS)]:
        rows = [[results[i,g,f,k] for k in ARMS] for i in range(144) for g in origins for f in rivals]
        wins = np.array([[r['winner']=='runner' for r in rs] for rs in rows],int)
        base,random,one,two = wins.reshape(144,-1,4).mean(1).T
        effects = _summaries(keys,draws,dict(primary=two-base,learning=two-random,
                                            duration=two-one,untrained=random-base,short=one-base))
        totals = {}
        for j,k in enumerate(ARMS):
            c = Counter()
            for rs in rows:
                c.update(rs[j]['tally'])
            totals[k] = dict(main=c['first']+c['later'],different=c['different'],tv=c['tv'],
                             resets=c['reset'],identical=sum(rs[0]['trace']==rs[j]['trace'] for rs in rows),
                             discordant=int((wins[:,j]!=wins[:,0]).sum()))
        panels[name] = dict(deals=len(rows),wins=dict(zip(ARMS,wins.sum(0).tolist())),
                            effects=effects,movement=totals)
    return dict(files=receipts,games=len(results),panels=panels)


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    print(json.dumps(report(cli.parse_args().folder),allow_nan=False,sort_keys=True))
