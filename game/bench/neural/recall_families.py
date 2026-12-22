"""E1257-58. Check paired memory ablations across the full family grid."""
from argparse import ArgumentParser
import json
from pathlib import Path
import re
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cache_strength import resample
import click_recall as clicks
from checkpoint_window import require
import turn_recall_score as field


def family(pair):
    result = []
    for side,name in zip(('corp','runner'),pair,strict=True):
        match = re.fullmatch(r'dev-'+side+'-([0-9]+)-[ab]',name)
        require(match is not None,'Unknown schedule')
        result.append(int(match[1]))
    return tuple(result)


def report(folder,pins=None):
    if pins:
        rows = [r for g,p in zip('ab',pins,strict=True) for r in clicks.panel(folder,g,p)]
        comparisons = [('first','each'),('round','first'),('each','current'),('full','first')]
    else:
        rows = [r for g,p in zip('ab',clicks.PINS,strict=True) for r in field.grid_rows(folder,g,p)[0]]
        comparisons = [('full','current'),('full','round'),('round','current'),('full','two')]
    schedules = {r['index']:r['schedule'] for r in rows}
    require(all(schedules[r['index']]==r['schedule'] for r in rows),'Different schedules')
    keys = [(family(schedules[i]),i) for i in range(144)]
    require({k for k,i in keys}=={(a,b) for a in range(1,13) for b in range(1,13)},'Incomplete cross')
    _,draws = resample(keys,draws=10000)
    panels = {}
    for name,foes in [('all',field.FIELD),('transfer',tuple(f for f in field.FIELD if f!='hard')),
                      ('hard',('hard',))]:
        groups = [[r for r in rows if r['index']==i and r['opponent'] in foes] for i in range(144)]
        require(all(len(g)==2*len(foes) for g in groups),'Missing games')
        data = panels[name] = {}
        for a,b in comparisons:
            x = np.array([np.mean([100*(int(r[a]['winner']=='runner')-int(r[b]['winner']=='runner'))
                                  for r in group]) for group in groups])
            effects = {side:[float(x[[k[j]==v for k,i in keys]].mean()) for v in range(1,13)]
                       for j,side in enumerate(('corp','runner'))}
            data[a+'_'+b] = dict(mean=float(x.mean()),interval=np.quantile(draws@x,[.025,.975]).tolist(),
                                 families=effects)
    return dict(pins=pins or clicks.PINS,panels=panels)


if __name__=='__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    cli.add_argument('--pins',nargs=2)
    print(json.dumps(report(**vars(cli.parse_args())),sort_keys=True,allow_nan=False))
