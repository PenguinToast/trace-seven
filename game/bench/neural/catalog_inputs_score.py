"""E1484. Paired contrasts for the frozen-policy catalogue interventions.

Run catalog_inputs_score.py from the same operator environment, once all
four draws are complete. No evaluation, training or new controls here.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_inputs as trial
from catalog_inputs import duel, field, require
from catalog_rivals_score import TRANSFERS, wins

PRIMARY = (('parent', 'shuffled'), ('fresh', 'parent'))
CONTRASTS = (*PRIMARY, ('parent', 'stats'))


def score(tables):
    require(len(tables) == field.DRAWS, 'Incomplete rotation')
    keys = {(r, s, 'control' if fixed else 'parent') for r,s,fixed in field.jobs()}
    for table in tables:
        original = {k:v for k,v in table.items() if k in keys}
        require(set(original) == keys, 'Missing reference')
        for panel in original.values():
            duel.validate(panel)
        trial.compare({k:v for k,v in table.items() if k not in keys}, original)
    groups = np.array(duel.GROUPS)
    rng = np.random.default_rng(1485)
    # A matchup carries all its shuffles, opponents, seats and variants.
    ids = {k: np.flatnonzero(groups == k) for k in trial.EDITIONS}
    samples = {k: rng.choice(i, (10000, len(i))) for k,i in ids.items()}
    fields = {'transfer': TRANSFERS, **{r: (r,) for r in field.RIVALS}}
    editions = {'expanded': trial.EDITIONS, **{k: (k,) for k in trial.EDITIONS}}
    primary, measures = {}, {}
    for seat in duel.SIDES:
        measures[seat] = {}
        for field_name, rivals in fields.items():
            data = {arm: np.stack([wins(tables, seat, r, arm) for r in rivals])
                    for arm in ('control', 'parent', *trial.ARMS)}
            panels = {}
            for edition, subset in editions.items():
                mask = np.isin(groups, subset)
                draws = np.concatenate([samples[k] for k in subset], axis=1)
                totals = {arm: int(w[:, :, mask].sum()) for arm,w in data.items()}
                n = int(data['parent'][:, :, mask].size)
                differences = {}
                for a,b in CONTRASTS:
                    delta = data[a] - data[b]
                    obs = delta[:, :, mask]
                    estimate = float(obs.mean()*100)
                    dist = delta.mean(axis=(0,1))[draws].mean(axis=1)*100
                    label = a + '-' + b
                    differences[label] = dict(points=round(estimate, 3),
                        paired_95=np.round(np.quantile(dist, [.025, .975]), 3).tolist(),
                        gained=int((obs == 1).sum()), lost=int((obs == -1).sum()),
                        net_by_draw=obs.sum(axis=(0,2)).tolist())
                    if (seat,field_name,edition) == ('runner','transfer','expanded') and (a,b) in PRIMARY:
                        primary[label] = estimate, dist
                panels[edition] = dict(games=n, wins=totals, differences=differences)
            measures[seat][field_name] = panels

    margin = float(np.quantile(np.max([abs(d-e) for e,d in primary.values()], axis=0), .95))
    return dict(**field.summary(tables), standard_identical=len(trial.ARMS)*len(field.RIVALS)*2*8*len(tables),
                runner_transfer_joint_95={k: [round(e-margin,3), round(e+margin,3)]
                                          for k,(e,_) in primary.items()}, measures=measures)


if __name__ == '__main__':
    print(json.dumps(score(trial.run('--read')), sort_keys=True, allow_nan=False))
