"""E1480. Can half as many alternative plays retain a useful gradient saving?

Run in E1478's operator CPU environment after all four policies verify.
No games, updates or new weights. Charge each extra line once.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0,str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from fork_allocation import select
import fork_follow_sample as study


def learner(mass,removed,counts):
    """Each draw gives one copy of each sampled matchup to every policy."""
    require(mass.shape == removed.shape == (counts.shape[1],)
            and np.isfinite(removed).all() and (removed >= 0).all()
            and ((mass >= 0) & (mass < 1)).all()
            and (removed[mass == 0] == 0).all(), 'Invalid pairing')
    active = counts * (mass > 0)
    have = active.sum(1)
    require((have > 0).all(), 'No opening')
    # The live arm can be the favorite or everything else. Swapping
    # the two leaves this priority exactly unchanged on the arena grid.
    picked = select(mass*(1-mass),active)
    spent = picked.sum(1)
    total = active @ removed
    random = total*(spent/have)
    return np.column_stack((have,spent,total,picked @ removed,random))


def metrics(rows):
    have,spent,total,selected,random = rows.T
    require((total > 0).all() and (spent <= have).all(), 'Missing savings')
    lift = 100*(selected-random)/total
    return dict(available=int(have[0]),selected=int(spent[0]),
                capture_pct=float(100*selected[0]/total[0]),
                random_pct=float(100*random[0]/total[0]),lift_pp=float(lift[0]),
                paired95=np.quantile(lift[1:],[.025,.975]).tolist())


def report():
    verified = study.report(False)
    n = study.N
    # Include absent openings. Recompute ranking and odd-size budgets
    # separately in every bootstrap sample, in registration order for ties.
    rng = np.random.default_rng(1480)
    counts = np.vstack((np.ones(n,dtype=np.int64),
                        rng.multinomial(n,np.full(n,1/n),size=8000)))
    values = {}
    for origin in study.ORIGINS:
        path = regular(study.ROOT/(origin+'.json'))
        record = json.loads(path.read_bytes())
        data = record['data']
        require(study.list_play.evidence([record['key'],data]) == verified['counts'][origin]['sha'],
                'Changed follow-up evidence')
        mass = np.array([r['mass'] if r else 0. for r in data['rows']])
        removed = np.array([r['moments'][2] if r else 0. for r in data['rows']])
        values[origin] = learner(mass,removed,counts)
    pooled = sum(values.values())
    require(np.isclose(pooled[0,2],verified['results']['removed'],atol=0,rtol=1e-12),
            'Unmatched full gradient saving')
    return dict(full=verified,half=metrics(pooled),by_policy={k:metrics(v) for k,v in values.items()})


if __name__ == '__main__':
    study.list_play.cpu()
    print(json.dumps(report(),sort_keys=True,allow_nan=False))
