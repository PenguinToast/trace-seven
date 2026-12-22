"""E1474. Score windows of Runner list access against matched opponents.

Run list_window_report.py --progress for counts only. Omit --progress once
both lanes publish. 'first' and 'second' identify masked turns. The first
minus both contrast restores second-turn titles after a masked first turn.
"""
from argparse import ArgumentParser
from collections import Counter
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cache_strength import require, resample
from checkpoint_window import regular
from list_effects import FIELD, GROUPS
import list_window as run


BASE = '98ab5dd595b97f5ab60d0c543ae08ba1b0f1fd915f7bdb02ad559ad8965734be'
PRIMARY = ('open_minus_both', 'first_minus_both')


def verified(progress, keys):
    require(run.ARMS == ('open', 'first', 'second', 'both') and run.FIELD == FIELD
            and run.ORIGINS == ('a0', 'a1', 'b0', 'b1') and run.WIDTH == 12, 'Changed window design')
    specs = {o: run.identity(o) for o in run.ORIGINS}
    require(all(s['base'] == BASE and s['config']['seed'] == 'window-dev-e1474-'+o[0]
                and s['config']['pool'] == 'dev' for o, s in specs.items())
            and len({s['checkpoints']['net'] for s in specs.values()}) == 4, 'Wrong development inputs')
    total, hashes, cells = Counter(), {}, {}
    for lane in ('a', 'b'):
        folder = run.ROOT/lane
        final = folder/'complete.json'
        published = not progress or final.exists()
        expected = json.loads(regular(final).read_bytes()) if published else None
        checked = {}
        for origin, rival, start in run.schedule(lane):
            name = f'{origin}-{rival}-{start}.json'
            path = folder/name
            if not published and not path.exists():
                continue
            rows, checked[name] = run.read(path, specs[origin], keys, rival, start)
            total['batches'] += 1
            for row in rows:
                key = row['index'], origin, rival
                require(row['seat'] == 'runner' and key not in cells, 'Wrong seat or duplicate registration')
                cells[key] = row['arms']
                for game in row['arms'].values():
                    total.update(games=1, steps=game['steps'])
        if published:
            require(checked == expected and len(checked) == 96, 'Incomplete or changed manifest')
        hashes[lane] = run.evidence(checked)
    if not progress:
        require(len(cells) == 2304 and total['games'] == 9216 and total['batches'] == 192,
                'Incomplete window experiment')
    return dict(totals=dict(total), sources=hashes), cells


def score(cells, keys):
    """Keep siblings, rivals, masks and games with no changed move together."""
    require(len(keys) == 144 and len(cells) == 2304, 'Expected complete paired grid')
    wins = np.empty((144, 4, 4, 4), np.int8)
    for i, index in enumerate(sorted(range(len(keys)), key=keys.__getitem__)):
        for j, origin in enumerate(run.ORIGINS):
            for k, rival in enumerate(FIELD):
                arms = cells[index, origin, rival]
                for a, arm in enumerate(run.ARMS):
                    wins[i, j, k, a] = int(arms[arm]['winner'] == 'runner')
    draws = resample(sorted(keys), draws=8000)
    results = {}
    for group, indices in GROUPS.items():
        field = np.take(wins, indices, axis=2)
        visible, first, second, both = np.moveaxis(100*field.mean(2), -1, 0)
        values = dict(open_minus_both=visible-both, first_minus_both=first-both,
                      open_minus_first=visible-first, open_minus_second=visible-second,
                      interaction=visible-first-second+both)
        grid = np.column_stack([v.mean(1) for v in values.values()])
        paired, crossed = (w @ grid for w in draws)
        effects = {}
        for i, (name, delta) in enumerate(values.items()):
            effects[name] = dict(pp=float(delta.mean()), by_learner=delta.mean(0).tolist(),
                                 paired95=np.quantile(paired[:, i], [.025, .975]).tolist(),
                                 family95=np.quantile(crossed[:, i], [.025, .975]).tolist())
            if group == 'transfer' and name in PRIMARY:
                tail = .025/len(PRIMARY)
                effects[name]['adjusted_family95'] = np.quantile(crossed[:, i], [tail, 1-tail]).tolist()
        counts = dict(zip(run.ARMS, field.sum((0, 1, 2)).tolist(), strict=True))
        results[group] = dict(n_each=field[..., 0].size, wins=counts, effects=effects)
    return results


def report(progress=False):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Expected CPU only')
    keys = run.families()
    summary, cells = verified(progress, keys)
    if not progress:
        summary['effects'] = score(cells, keys)
    return summary


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--progress', action='store_true')
    print(json.dumps(report(cli.parse_args().progress), sort_keys=True, allow_nan=False))
