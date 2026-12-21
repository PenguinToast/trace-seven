"""E970. Check persistence of gains on the frozen Stride development grids.

From operator game/ use -IB, pinned Bun on PATH and CUDA hidden. With no
arguments read only through midpoint. Supply --endpoint SHA256 for the
published age-240 summary. Never run a player or select a rate.

A longer unchanged run earns priority only on broad transfer. Require a
positive one-sided 95% lower bound and positive changes after each grid or
family omission for every seat x rate, plus nonnegative pooled late change
for each seat. Rates inherit different parents. Condition on all four
learners and the 12 x 12 development field.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
from statistics import NormalDist
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from identity_transfer import won
from opening_noise import RELAY, STRIDE
import pooled_growth as growth
from pooled_growth import LANES, MID, ROUNDS, SIDES, TRANSFER, panels


MID_PIN = '0b127f8302514fa7ac25e14b632ee0cab2f53f197a6598aea69b5c71043177be'
RATES = ('base', 'fast')


def _saved(field, age, pin):
    raw = regular(field.root/f'through-{age}.json').read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed Stride panel summary')
    return json.loads(raw)


def histories(endpoint):
    old, new = panels.study(relay=True), panels.study(stride=True)
    previous, relay = growth.read(old, ROUNDS, RELAY)
    start = _saved(new, 0, STRIDE)
    mid = _saved(new, MID, MID_PIN)
    age = MID if endpoint is None else ROUNDS
    current, stride = growth.read(new, age, endpoint)
    require(old.plan.PAST_SHA == new.plan.PAST_SHA and
            all(d['reference'] == previous['reference'] and d['linux_reference'] == old.plan.REFERENCE
                for d in (start, mid, current)), 'Different development evaluator')
    for saved in (start, mid):
        require(saved['controls'] == current['controls']
                and all(current['growth'][k] == v for k, v in saved['growth'].items())
                and all(current['panels'][job][k]['sha'] == v['sha']
                        for job, points in saved['panels'].items() for k, v in points.items()),
                'Changed Stride history')
    if endpoint is None:
        # pooled_growth.read verifies the complete paired report only at 240.
        checked = growth.growth(stride, [0, MID], current['mean_gpu_hours_per_learner'], rule=new.rule)
        require(current == mid and json.loads(json.dumps(checked)) == mid['growth'], 'Changed midpoint scores')
    require(len({v for d in (previous, current) for cache in d['controls'].values()
                 for v in cache.values()}) == 16, 'Shared controls across grids or redraws')

    # Each rate has one learner on A and another on B. Neither age nor
    # rate creates another independent observation of the family pair.
    ages = (0, MID) if endpoint is None else (0, MID, ROUNDS)
    tables, ids, weights = {k: [] for k in RATES}, {}, set()
    for a, b in zip(relay, stride, strict=True):
        for i, lane in enumerate(LANES):
            rate = RATES[int(i == new.rule.TREATMENT[b])]
            require(old.rule.rate(a, i) == new.rule.rate(b, i)
                    and relay[a][lane, ROUNDS]['sha'] == stride[b][lane, 0]['sha'],
                    'Changed continuation or rate')
            stages = [relay[a][lane, t] for t in (0, ROUNDS)] + [stride[b][lane, t] for t in ages]
            points = []
            for j, stage in enumerate(stages):
                if j != 2:  # The exact boundary policy played again on fresh openings.
                    require(stage['sha'] not in weights, 'Reused checkpoint')
                    weights.add(stage['sha'])
                games = {g.families: g for g in stage['games']}
                require(len(games) == len(stage['games']) == 144 and
                        all(len({key[k] for key in games}) == 12 for k in (0, 1)),
                        'Incomplete family grid')
                for key, g in games.items():
                    signature = (g.identities, g.lists, g.labels)
                    require(not g.capped and ids.setdefault(key, signature) == signature,
                            'Changed registration or capped decision')
                points.append(games)
            tables[rate].append(points)
    require(len(ids) == 144 and all(len(t) == 2 for t in tables.values()), 'Unmatched family cells')
    return tables, sorted(ids)


def estimate(x):
    """Percentage points. Keep both openings and all rivals paired by cell."""
    cells = 100*x.mean(axis=(0, 2))
    point = float(cells.mean())
    se = float(cells.std(ddof=1)/np.sqrt(len(cells)))
    z = NormalDist().inv_cdf
    return dict(pp=point, paired95_pp=[point-z(.975)*se, point+z(.975)*se] if se else None,
                lower95_pp=point-z(.95)*se if se else None)


def path(outcomes, keys, seat):
    """Grid x registration x rival x age. Age order is E859 0/240 and E900 0/120[/240]."""
    require(outcomes.ndim == 4 and outcomes.shape[:2] == (2, len(keys))
            and outcomes.shape[-1] in (4, 5) and np.isin(outcomes, [0, 1]).all(), 'Invalid scores')
    old, bridge, start, mid, *end = np.moveaxis(outcomes.astype(int), -1, 0)
    change = (end[0] if end else mid)-start
    full = estimate(change)
    full['by_grid_pp'] = (100*change.mean(axis=(1, 2))).tolist()
    for axis, idx in (('own', SIDES.index(seat)), ('opposing', 1-SIDES.index(seat))):
        labels = np.array([key[idx] for key in keys])
        deleted = [100*change[:, labels != family].mean() for family in np.unique(labels)]
        full['omit_'+axis+'_range_pp'] = [float(min(deleted)), float(max(deleted))]
    # Add within-course paired gains, cancelling a pure opening redraw.
    out = dict(stride=full, both_courses=estimate(bridge-old+change))
    if end:
        late = end[0]-mid
        # Per game the first change either survives or is reversed.
        # Net counts are algebraic descriptions of the fixed replays.
        kept = int(((mid-start)*(late == 0)).sum())
        transient = int(((mid-start)*(late != 0)).sum())
        new = int((late*(mid == start)).sum())
        require(kept+new == change.sum() and new-transient == late.sum(), 'Unpaired trajectory')
        out.update(late=estimate(late), net_wins=dict(retained=kept, midpoint_only=transient, new_late=new))
    return out


def allocation(transfer):
    """Intersection-union screen. No Hard results enter this decision."""
    failures, bounds = [], []
    for seat in SIDES:
        pair = [transfer[seat][rate] for rate in RATES]
        if sum(r['net_wins']['new_late']-r['net_wins']['midpoint_only'] for r in pair) < 0:
            failures.append(seat+' pooled late decline')
        for rate, result in zip(RATES, pair, strict=True):
            entry = result['stride']
            lower = entry['lower95_pp']
            bounds.append(lower)
            if lower is None or lower <= 0:
                failures.append(seat+' '+rate+' uncertain growth')
            if min(*entry['by_grid_pp'], entry['omit_own_range_pp'][0], entry['omit_opposing_range_pp'][0]) <= 0:
                failures.append(seat+' '+rate+' sensitive to grid or family')
    # For the minimum of the four fixed effects the minimum lower bound
    # covers whenever the bound for the true weakest effect covers.
    return dict(priority='matched experiment' if failures else 'unchanged continuation',
                minimum_lower95_pp=min(bounds) if None not in bounds else None, reasons=failures)


def report(endpoint=None):
    tables, keys = histories(endpoint)
    result = {}
    for group, rivals in [('hard', ('hard',)), ('transfer', TRANSFER)]:
        result[group] = {}
        for seat in SIDES:
            result[group][seat] = {}
            for rate, courses in tables.items():
                values = np.array([[[[won(t[k], seat, r) for t in points] for r in rivals]
                                    for k in keys] for points in courses])
                result[group][seat][rate] = path(values, keys, seat)
    return dict(midpoint=MID_PIN, endpoint=endpoint, relay=RELAY, results=result,
                allocation=allocation(result['transfer']) if endpoint else None)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--endpoint', metavar='SHA256')
    print(json.dumps(report(cli.parse_args().endpoint), allow_nan=False))
