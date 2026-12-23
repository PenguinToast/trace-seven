"""E1531. Score every scheduled Runner start, retaining all common misses.

Run intent_score.py after all four intent_plan.py shards finish. No filters
on achieved coverage or game outcomes. Positive gains favor named actions.
"""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import intent_plan as plan
from intent_plan import ARMS, STAGES, first, require
from response_grid import resample, _summaries
from turn_robust import families


PAIRS = [('opening', 'plain')]
for name in STAGES:
    named, rank, release = (name+'_'+k for k in ('named', 'rank', 'release'))
    PAIRS.extend([(named, release), (named, rank), (rank, release), (named, 'plain'),
                  (named, 'opening'), (release, 'opening')])

SCOPES = dict(transfer=first.FIELD[:2], **{foe: (foe,) for foe in first.FIELD})


def check(row):
    choices = row['choices']
    require(choices == plan.select(row['table'], row['names']) and set(row['games']) == set(ARMS),
            'Unexpected treatment')
    require(row['issue'] in (None, 'no-root', 'incomplete')
            and (row['table'] is None) == bool(row['issue'])
            and (row['root'] is None) == (row['issue'] == 'no-root'), 'Unknown failure')
    preview = {k: v for k, v in row.items() if k != 'games'}
    plan.join([preview], [row['games'][a] for a in ARMS])
    for arm, game in row['games'].items():
        require(isinstance(game['steps'], int) and 0 <= game['steps'] <= 3000
                and len(game['trace']) == 64, 'Invalid game receipt')
        if game['kind'] == 'invalid':
            require(game['steps'] == 3000, 'Unexplained nonterminal')
        if game['event'] is not None:
            require(choices[arm][1] and choices[arm][2] is not None, 'No scheduled click')


def delta(rows, left, right):
    pairs = [(r['games'][left], r['games'][right]) for r in rows]
    wins = np.array([[p['winner']=='runner', q['winner']=='runner'] for p, q in pairs], dtype=int)
    d = wins[:, 0]-wins[:, 1]
    # If both paths have identical histories, scoring their common cap
    # as a loss or a win cannot affect the contrast.
    different = np.array([p['trace'] != q['trace'] for p, q in pairs])
    require(not np.any(d[~different]), 'Different winners with identical trajectories')
    if left.endswith('_named') and right.endswith(('_release', '_rank')):
        changed = ('rank', 'different') if right.endswith('_release') else ('different',)
        require(all(bool(diff) == bool(p['event'] and p['event']['status'] in changed)
                    for diff, (p, _) in zip(different, pairs, strict=True)), 'Wrong treatment coverage')
    low, high = [int(sum(ch and pair[i]['winner'] is None
                         for pair, ch in zip(pairs, different, strict=True))) for i in (1, 0)]
    item = dict(changed=int(different.sum()), gains=int((d > 0).sum()), losses=int((d < 0).sum()),
                cap_range_pp=[100*float(d.sum()-low)/len(d), 100*float(d.sum()+high)/len(d)])
    return d, item


def coverage(rows, stage):
    hist = Counter()
    scored = Counter()
    slots = Counter()
    gains = []
    for r in rows:
        arm = stage+'_named'
        b, j, wanted = r['choices'][arm]
        if not j:
            hist['unplanned'] += 1
            gains.append(0.)
            continue
        require(wanted and j in STAGES[stage], 'Scheduled outside stage')
        slots[str(j)] += 1
        e = r['games'][arm]['event']
        hist['unreached' if e is None else e['status']] += 1
        for v in r['statuses'][b][j][1:]:
            scored[v or 'unreached'] += 1
        diff = np.asarray(r['table'][b][j][1:])-np.asarray(r['table'][b][0][1:])
        gains.append(float(50*diff.mean()))
    require(sum(hist.values()) == len(rows) and sum(scored.values()) == 3*sum(slots.values()),
            'Incomplete opportunities')
    return dict(live=dict(hist), scoring=dict(scored), slots=dict(slots), fit_pp=float(np.mean(gains)))


def panel(rows, keys, draws):
    require([r['index'] for r in rows] == [i for i in range(144) for _ in range(len(rows)//144)],
            'Unbalanced field')
    wins = {arm: sum(r['games'][arm]['winner']=='runner' for r in rows) for arm in ARMS}
    caps = {arm: sum(r['games'][arm]['winner'] is None for r in rows) for arm in ARMS}
    effects, metrics = {}, {}
    for lft, rgt in PAIRS:
        name = lft+'_vs_'+rgt
        d, effects[name] = delta(rows, lft, rgt)
        metrics[name] = d.reshape(144, -1).mean(axis=1)
    for name, result in _summaries(keys, draws, metrics).items():
        del result['leave_one_family_pp']
        effects[name].update(result)
    return dict(starts=len(rows), issues=dict(Counter(r['issue'] for r in rows if r['issue'])),
                wins=wins, caps=caps, effects=effects, coverage={k: coverage(rows, k) for k in STAGES})


def report(rows, keys=None):
    ordered = sorted(rows, key=lambda r: (r['index'], r['grid'], first.FIELD.index(r['corp'])))
    require([(r['index'], r['grid'], r['corp'], r['turn']) for r in ordered] ==
            [(i, g, f, (3, 6)[(i+int(g=='b'))%2]) for i in range(144) for g in 'ab' for f in first.FIELD],
            'Wrong development schedule')
    for r in ordered:
        check(r)
    keys = families() if keys is None else keys
    draws = resample(keys, draws=10000)
    def group(foes, grids='ab'):
        return panel([r for r in ordered if r['corp'] in foes and r['grid'] in grids], keys, draws)
    return dict(**{k: group(v) for k, v in SCOPES.items()},
                grids={g: group(SCOPES['transfer'], g) for g in 'ab'},
                forecast_steps=sum(r['steps'] for r in ordered),
                live_steps=sum(game['steps'] for r in ordered for game in r['games'].values()))


def digest():
    files = sorted(plan.OUTPUT.glob('*.json'))
    require(len(files)==288, 'Incomplete archive')
    h = sha256()
    for f in files:
        h.update(f.name.encode()+b'\0'+sha256(f.read_bytes()).digest())
    return h.hexdigest()


def verified():
    before = digest()
    scores = report(plan.read())
    require(digest() == before, 'Archive changed while reading')
    return dict(archive=before, **scores)


if __name__ == '__main__':
    print(json.dumps(verified(), sort_keys=True, allow_nan=False))
