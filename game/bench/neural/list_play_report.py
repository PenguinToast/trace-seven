"""E1449. Score direct access to the two registrations on complete paired fields.

Run list_play_report.py --progress during the trial. Omit --progress only after
both lanes publish. The E1445 scores are fixed using other deals, list
variants and opposing families, with no games against Hard in discovery.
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
import list_effects
import list_play as run
import variant_transfer


DRIVER = '98ab5dd595b97f5ab60d0c543ae08ba1b0f1fd915f7bdb02ad559ad8965734be'
PHASES = (*run.PHASES[:-1], 'same')


def verified(progress, keys):
    require(run.ARMS == list_effects.ARMS and run.FIELD == list_effects.FIELD, 'Changed arm or rival order')
    specs = {o: run.identity(o) for o in run.ORIGINS}
    require(all(s['code'] == DRIVER and s['config']['seed'] == 'list-dev-e1448-'+o[0]
                and s['config']['pool'] == 'dev' for o, s in specs.items())
            and len({s['checkpoints']['net'] for s in specs.values()}) == 4, 'Changed scorer')
    total, hashes, cells = Counter(), {}, {}
    for lane in ('a', 'b'):
        folder = run.ROOT/lane
        final = folder/'complete.json'
        expected = None
        if not progress or final.exists():
            expected = json.loads(regular(final).read_bytes())
        checked = {}
        for origin, rival, start in run.schedule(lane):
            name = f'{origin}-{rival}-{start}.json'
            path = folder/name
            if progress and expected is None and not path.exists():
                continue
            rows, checked[name] = run.read(path, specs[origin], keys, rival, start)
            if expected is not None:
                require(expected[name] == checked[name], 'Changed published data')
            total['batches'] += 1
            for row in rows:
                key = row['seat'], row['index'], origin, rival
                require(key not in cells, 'Duplicate game')
                cells[key] = row['arms']
                for game in row['arms'].values():
                    total.update(games=1, steps=game['steps'], **game['phases'])
        if expected is not None:
            require(checked == expected and len(checked) == 96, 'Missing or extra batch')
        hashes[lane] = run.evidence(checked)
    summary = dict(totals=dict(total), sources=hashes)
    if not progress:
        require(len(cells) == 4608 and total['games'] == 23040 and total['batches'] == 192,
                'Incomplete planning diagnostic')
    return summary, cells


def by_phase(wins, first, draws):
    """Attribute full-game differences by the first changed voluntary draw.

    Each comparison includes every game, even if no action changed. Effects
    include the entire subsequent treatment. No inference about intervening
    on just that phase is available from these trajectories.
    """
    require(first.shape == wins.shape == (144, 4, 4, 5) and (first[..., 0] == len(PHASES)-1).all()
            and np.isin(first, range(len(PHASES))).all(), 'Invalid change records')
    delta = wins[..., :1].astype(float)-wins
    require((delta[first == len(PHASES)-1] == 0).all(), 'Winner changed without a different choice')
    result = {}
    for group, rivals in list_effects.GROUPS.items():
        result[group] = {}
        for arm, name in enumerate(run.ARMS[1:], 1):
            d = delta[:, :, list(rivals), arm]
            category = first[:, :, list(rivals), arm]
            by = {}
            for i, phase in enumerate(PHASES):
                use = category == i
                shift = 100*(d*use).mean((1, 2))
                by[phase] = dict(games=int(use.sum()), open_only=int((d[use] > 0).sum()),
                                 masked_only=int((d[use] < 0).sum()), pp=float(shift.mean()),
                                 family95=np.quantile(draws @ shift, [.025, .975]).tolist())
            require(sum(v['games'] for v in by.values()) == d.size
                    and np.isclose(sum(v['pp'] for v in by.values()), 100*d.mean()),
                    'Incomplete change accounting')
            result[group][name] = by
    return result


def score(cells, order, keys, seat, difficulty):
    wins = np.empty((144, 4, 4, 5), np.int8)
    first = np.empty_like(wins)
    for i, index in enumerate(order):
        for j, origin in enumerate(run.ORIGINS):
            for k, rival in enumerate(run.FIELD):
                arms = cells[seat, index, origin, rival]
                for a, name in enumerate(run.ARMS):
                    row = arms[name]
                    wins[i, j, k, a] = int(row['winner'] == seat)
                    change = row['first']
                    first[i, j, k, a] = PHASES.index('same' if change is None else change['phase'])
    effects = list_effects.analyze(wins, keys, difficulty)
    _, draws = resample(keys, draws=8000)
    # Four primary effects across both seats. Keep the individual rival
    # comparisons, interactions and phase estimates exploratory.
    primary = 100*wins[:, :, :3].mean((1, 2))
    both, own, opposing, neither, _ = primary.T
    for name, change in [('own', (both-opposing+own-neither)/2), ('opposing', (both-own+opposing-neither)/2)]:
        row = effects['transfer']['effects'][name]
        require(np.isclose(change.mean(), row['pp']), 'Different primary estimates')
        row['adjusted_family95'] = np.quantile(draws @ change, [.025/4, 1-.025/4]).tolist()
    return dict(effects=effects, first_change=by_phase(wins, first, draws))


def report(progress):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Expected CPU only')
    keys = run.families()
    summary, data = verified(progress, keys)
    if progress:
        return summary
    order = sorted(range(len(keys)), key=keys.__getitem__)
    difficulty, _, _ = variant_transfer.prepare()
    return dict(**summary, discovery=variant_transfer.transfer.E1358,
                seats={s: score(data, order, sorted(keys), s, difficulty[s]) for s in run.SIDES})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--progress', action='store_true')
    print(json.dumps(report(cli.parse_args().progress), sort_keys=True, allow_nan=False))
