"""E1383. Score E1382's two-turn factorial comparison only after full coverage.

Use turn_blocks_score.py --progress from operator game/ for a read-only
receipt check without reporting outcomes. Omit --progress for the final
report. Keep all siblings, assignments and shuffles in each resample.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require, regular
import turn_blocks as b
from turn_robust import families, resample, _summaries


PILOT = 'c7154607a3b5d503479dbb4c30aa5b4f7b1008da87ce398960e7048fd526c682'
GROUPS = {'transfer': ('medium', 'guarded'), **{r: (r,) for r in b.FIELD}, 'all': b.FIELD}
SCHEDULES = ('early', 'late', *b.FLIPS)


def effects(wins):
    """Average both orientations, then form the factorial contrasts."""
    require(wins.ndim == 2 and wins.shape[1] == len(b.ARMS)
            and ((wins >= 0) & (wins <= 1)).all(), 'Incomplete block array')
    y = dict(zip(b.ARMS, wins.T, strict=True))
    same, both, opening, follow = [(y[k+'0']+y[k+'1'])/2
                                   for k in ('same','both','opening','follow')]
    return dict(within=(same+both-opening-follow)/2, across=same-both,
                boundary=both-follow, growth=y['late']-y['early'])


def route(row, seed):
    """Check controller timing from the public round log without calling roles()."""
    arm = row['arm']
    key = f"{seed}/{row['index']}/"
    offset = sha256((key+'offset').encode()).digest()[0] % 2
    sequence = bytearray()
    switches = eligible = within = 0
    for turn, n in row['segments']:
        k, second = divmod(max(turn, 1)-1+offset, 2)
        crossed = second and turn >= 2
        if crossed:
            eligible += 1
        if arm in ('early', 'late'):
            a = z = int(arm == 'late')
        else:
            original = (sha256((key+str(k)).encode()).digest()[0] % 2) != int(arm[-1])
            a = original != bool(crossed and arm[:-1] in ('both', 'opening'))
            z = original != bool(crossed and arm[:-1] in ('both', 'follow'))
        if n:
            if sequence:
                switches += int(sequence[-1] != a)
            within += int(n > 1 and a != z)
            sequence.append(a)
            sequence.extend(bytes([z])*(n-1))
    require(sha256(sequence).hexdigest() == row['route']
            and sum(sequence) == row['tally'].get('late_rows', 0), 'Controller log mismatch')
    return Counter(games=1, rows=len(sequence), late=sum(sequence), boundaries=switches,
                   within=within, second_openings=eligible, no_second=int(not eligible))


def collect(progress):
    rows, receipts, totals = {}, {}, Counter()
    specs = [b.identity(origin) for origin in b.ORIGINS]
    for key in ('runtime', 'torch', 'code', 'reference', 'chain'):
        require(all(s[key] == specs[0][key] for s in specs), 'Mixed evaluation setup')
    require(specs[0]['code']['turn_blocks.py'] == PILOT, 'Changed driver since pilot')
    exposure = {k: Counter() for k in SCHEDULES}
    for spec in specs:
        origin = spec['origin']
        for shard in range(b.SHARDS):
            name = f'{origin}-{shard}'
            folder = b.OUTPUT/name
            final = folder/'complete.json'
            receipt = None
            if not progress or final.exists():
                raw = regular(final).read_bytes()
                receipt = json.loads(raw)
                require(receipt['spec'] == spec and
                        set(receipt['batches']) == {str(i) for i in b.offsets(shard)}, 'Mixed receipt')
                receipts[name] = sha256(raw).hexdigest()
            for start in b.offsets(shard):
                if receipt is None and not (folder/f'{start}.json').exists():
                    continue
                doc, pin = b.checked(folder, spec, start)
                if receipt is not None:
                    require(receipt['batches'][str(start)] == pin, 'Changed completed batch')
                totals.update(batches=1, seconds=doc['seconds'], observations=doc['rows'])
                for r in doc['games']:
                    key = (origin, r['index'], r['corp'], r['arm'])
                    require(key not in rows, 'Repeated game')
                    rows[key] = r['winner'] == 'runner'
                    exposure[r['arm'].rstrip('01')].update(route(r, spec['seed']))
    require(sum(v['rows'] for v in exposure.values()) == totals['observations'], 'Lost exposure')
    summary = dict(**totals, games=len(rows), complete=receipts)
    if progress:
        return summary
    require(len(rows) == 144*len(b.ORIGINS)*len(b.FIELD)*len(b.ARMS), 'Incomplete field')
    wins = np.array([[[[rows[g, i, r, k] for k in b.ARMS] for r in b.FIELD]
                      for g in b.ORIGINS] for i in range(144)], dtype=np.int8)
    return dict(**summary, exposure=exposure, panels=analyze(wins, families()))


def analyze(wins, keys):
    require(wins.shape == (144, 4, 3, 10) and np.isin(wins, [0, 1]).all()
            and len(keys) == 144, 'Wrong outcome panel')
    draws = resample(keys, draws=10000)
    result = {}
    for label, rivals in GROUPS.items():
        section = np.take(wins, [b.FIELD.index(r) for r in rivals], axis=2)
        rows = section.mean(axis=2)
        contrasts = _summaries(keys, draws, effects(rows.mean(axis=1)))
        for group, indices in {**{g:[i] for i,g in enumerate(b.ORIGINS)}, 'a':[0,1], 'b':[2,3]}.items():
            for k, v in effects(rows[:, indices].mean(axis=1)).items():
                contrasts[k].setdefault('by_origin', {})[group] = 100*float(v.mean())
        for value in contrasts.values():
            value['positive_both_grids'] = all(value['by_origin'][x] > 0 for x in 'ab')
            value['supported'] = value['positive_both_grids'] and value['paired95_pp'][0] > 0
        counts = dict(zip(b.ARMS, section.sum(axis=(0,1,2)).tolist(), strict=True))
        result[label] = dict(n_each=section.size//len(b.ARMS), wins=counts, contrasts=contrasts)
    return result


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--progress', action='store_true')
    print(json.dumps(collect(cli.parse_args().progress), sort_keys=True, allow_nan=False))
