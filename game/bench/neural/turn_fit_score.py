"""E1257. Check recurrent training comparisons before reporting held scores.

Use turn_fit_score.py FOLDER SHA0 SHA1 SHA2 SHA3 with the four
authenticated CPU fits. Scores are diagnostics, never win estimates.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular,require
from turn_fit import ARMS,STEPS,BATCH,SIZE,source,PIN,fit


def validate(r,i):
    held = list(range(0,fit.GAMES,3))
    require(r['slot']==i and r['parent']==source.PARENTS[i] and r['seed']==125700+i
            and r['source']==PIN and r['held']==held and len(held)==36
            and len(set(r['fit']))==len(r['fit'])>=60 and set(r['fit'])<=set(range(fit.GAMES))-set(held)
            and r['rate']==(3e-6 if i in source.GROUPS['lower'] else 6e-6)
            and (r['steps'],r['batch'],r['size'])==(STEPS,BATCH,SIZE)
            and set(r['scores'])==set(r['diagnostics'])==set(r['relative'])==set(ARMS),
            'Wrong parent, schedule or arms')
    stats = r['diagnostics']
    base = np.array(stats['short']['losses'])
    counts = [(row['count'],row.get('n')) for row in r['scores']['short']]
    require(len(counts)==72 and all(n>0 and (k is None if j%2==0 else 0<=k<=n)
                                    for j,(n,k) in enumerate(counts)), 'Wrong seat coverage')
    for arm in ARMS:
        d = stats[arm]
        x = np.array(d['losses'])
        require(x.shape == base.shape and len(x)==len(d['norms'])==len(d['cuts'])==STEPS
                and np.isfinite(x).all() and all(0<n<np.inf for n in d['norms'])
                and np.array_equal(x[0],base[0]) and np.array_equal(x[:,[0,3]],base[:,[0,3]])
                and [(row['count'],row.get('n')) for row in r['scores'][arm]]==counts
                and all((row['last'] is None)==(row['n']==0) for row in r['scores'][arm][1::2]),
                'Changed first forward, minibatch or held seats')
    require(sum(stats['short']['cuts'])>sum(stats['long']['cuts'])
            and sum(stats['round']['cuts'])>sum(stats['long']['cuts'])
            and r['relative']['short']==0 and all(0<r['relative'][a]<np.inf for a in ARMS[1:]),
            'Missing intervention')
    return np.array([k is not None and k>0 for _,k in counts[1::2]])


def summarize(records):
    require(len(records)==4 and all(r['code']==records[0]['code'] and r['fit']==records[0]['fit']
                                    for r in records), 'Inconsistent split or sources')
    masks = [validate(r,i) for i,r in enumerate(records)]
    common = np.logical_and.reduce(masks)
    draws = np.random.default_rng(1257)
    report = {}
    for label,side in [('runner',1),('corp',0),('last',1)]:
        subset = common if label=='last' else np.ones(36,dtype=bool)
        n = int(subset.sum())
        require(n>0, 'No common games')
        weights = draws.multinomial(n,np.full(n,1/n),10000)
        def scores(arm):
            a = np.array([[s['last' if label=='last' else 'all'] for j,s in
                          enumerate(rec['scores'][arm][side::2]) if subset[j]] for rec in records])
            require(a.shape==(4,n,4) and np.isfinite(a).all() and (a[:,:,2]>=-1e-12).all(),
                    'Invalid menu statistics')
            return a*1.e6
        x = {arm:scores(arm) for arm in ARMS}
        changes = {}
        for a,b in [('long','short'),('round','short'),('long','round')]:
            delta = x[a]-x[b]
            table = changes[a+'-'+b] = {}
            for j,name in enumerate(('gae','terminal','kl','brier')):
                values = delta[:,:,j]
                by_pair = values.mean(0)
                table[name] = dict(mean=float(by_pair.mean()),by_fit=values.mean(1).tolist(),
                                   interval=np.quantile(weights@by_pair/n,[.025,.975]).tolist())
        report[label] = dict(n=n,points={a:v.mean((0,1)).tolist() for a,v in x.items()},changes=changes)
    return report


def report(folder,pins):
    records = []
    for i,pin in zip(range(4),pins,strict=True):
        raw = regular(folder/f'turn-fit-e1257-{i}.json').read_bytes()
        require(sha256(raw).hexdigest()==pin,'Changed publication')
        records.append(json.loads(raw))
    return dict(pins=pins,metrics=summarize(records),relative=[r['relative'] for r in records])


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    cli.add_argument('pins',nargs=4)
    print(json.dumps(report(**vars(cli.parse_args())),sort_keys=True,allow_nan=False))
