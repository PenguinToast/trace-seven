"""E1179. Do matchup gains against Hard extend to another learner, deal and rival?

From operator game/ with one BLAS thread run sustain_transfer.py --mid SHA256
on the E1148 through-120.json receipt with CUDA hidden. Use --archived for an E1027 score-only
rehearsal. No training, candidate gameplay or confirmation inputs.
"""
import argparse
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cache_strength import FINAL, LANES, MID, SIDES, align, growth, panels, read, regular, require, resample, saved
from scored_history import PINS, _paired, scores_only


ZERO = '64675cc608ada25610d0909387b97fe27041abd5821a590ade02aa6dc54e1d98'
DONORS = ('A0', 'A1', 'B0', 'B1')
PEERS = (3, 2, 1, 0)
DRAWS = 8000


def load(mid):
    if mid is None:
        field = panels.study(cache=True)
        pin = PINS[field.receipt][2]
        _, rows = scores_only(field, pin)
        return field, rows, pin
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Run the operator CPU scorer with CUDA hidden')
    field = panels.study(sustain=True)
    zero = saved(field, 0, ZERO)
    through = saved(field, MID, mid)
    proof, rows = read(field, MID)
    require(proof == through and proof['reference'] == field.reference()
            and set(proof['panels']) == set(zero['panels']) == set(field.rule.SEEDS)
            and all(set(entries) == {f'{lane}-{t}' for lane in LANES for t in ages}
                    for doc, ages in ((zero, (0,)), (proof, (0, MID))) for entries in doc['panels'].values())
            and proof['linux_reference'] == field.plan.REFERENCE
            and all(proof[k] == zero[k] for k in ('controls', 'reference', 'linux_reference'))
            and all(proof['panels'][j][k] == rec
                    for j, entries in zero['panels'].items() for k, rec in entries.items())
            and proof['growth']['0'] == zero['growth']['0'], 'Changed opening checkpoint or controls')
    rebuilt = growth(rows, [0, MID], proof['mean_gpu_hours_per_learner'], rule=field.rule)
    require(json.loads(json.dumps(rebuilt, allow_nan=False)) == proof['growth'], 'Changed midpoint results')
    raw = regular(field.plan.TARGET/'origins.json').read_bytes()
    parents = field.plan.parents.decode(raw, field.rule.PARENTS)
    for job in field.rule.SEEDS:
        for i, lane in enumerate(LANES):
            parent = parents[job][lane]
            require(parent['job'] == 'sweep-'+job[-1] and parent['lane'] == i and parent['update'] == 240
                    and parent['checkpoint'] == rows[job][lane, 0]['sha']
                    and parent['rate'] == field.rule.rate(job, i), 'Changed Sweep ancestry')
    return field, rows, mid


def layout(field, rows):
    """Prove the peer map before interpreting the learner dimension."""
    require(tuple(rows) == tuple(field.rule.SEEDS) and len(rows) == 2
            and tuple(LANES) == ('lane0', 'lane1') and tuple(FINAL) == ('hard', 'medium', 'guarded', 'past')
            and MID == 120, 'Unexpected learner or rival order')
    rates = [field.rule.rate(job, i) for job in rows for i in range(2)]
    require(rates == [3e-6, 6e-6, 6e-6, 3e-6] and
            all(i//2 != j//2 and rates[i] == rates[j] for i, j in enumerate(PEERS)), 'Wrong paired rates')
    seen = set()
    for group in rows.values():
        baseline = _paired(group[LANES[0], 0]['games'])
        for lane in LANES:
            for age in (0, MID):
                entry = group[lane, age]
                require(entry['sha'] not in seen and entry['sha'] != field.plan.PAST_SHA
                        and _paired(entry['games']) == baseline, 'Repeated policy or changed openings')
                seen.add(entry['sha'])
    return align(rows, (0, MID))


def _ratio(mask, delta, weights):
    # Shapes are [4,144] and [draws,144]. Normalize each learner
    # independently so larger numbers of flips do not select a policy.
    n = weights @ mask.T
    if np.any(n <= 0):
        return None
    return (weights @ (delta*mask).T)/n


def _interval(gained, lost, delta, weights):
    upper = _ratio(gained, delta, weights)
    lower = _ratio(lost, delta, weights)
    if upper is None or lower is None:
        # A stratum vanished in at least one replicate. Never drop draws.
        return None
    return np.quantile(100*(upper-lower).mean(axis=1), [.025, .975]).tolist()


def _contrast(flips, delta, draws):
    gained, lost = flips == 1, flips == -1
    require(np.all(gained.any(axis=1) & lost.any(axis=1)), 'No Hard reversals in one direction')
    groups = {}
    for key, mask in [('gained', gained), ('lost', lost), ('unchanged', flips == 0)]:
        count = mask.sum(axis=1)
        require(np.all(count > 0), 'Missing stable Hard games')
        groups[key] = dict(openings=count.tolist(), change_pp=(100*(mask*delta).sum(axis=1)/count).tolist())
    changes = np.subtract(groups['gained']['change_pp'], groups['lost']['change_pp'])
    return dict(pp=float(changes.mean()), paired95_pp=_interval(gained, lost, delta, draws[0]),
                crossed95_pp=_interval(gained, lost, delta, draws[1]), by_donor_pp=changes.tolist(),
                by_source_grid_pp=changes.reshape(2, 2).mean(axis=1).tolist(), groups=groups)


def _families(keys, flips, delta):
    """Omit each family once, preserving the equal weights across the four donors."""
    out = {}
    for axis, name in enumerate(SIDES):
        index = np.asarray([k[0][axis] for k in keys])
        labels = np.unique(index)
        keep = (labels[:, None] != index[None, :]).astype(float)
        require(keep.shape == (12, 144) and (keep.sum(1) == 132).all(), 'Wrong family coverage')
        better = _ratio(flips == 1, delta, keep)
        worse = _ratio(flips == -1, delta, keep)
        out[name] = None if better is None or worse is None else (100*(better-worse).mean(axis=1)).tolist()
    return out


def assess(keys, table, draws):
    # [policy, age, physical registration pair, candidate/control, rival]
    data = np.asarray(table)
    require(data.shape == (4, 2, 144, 2, 4) and np.isin(data, [0, 1]).all(), 'Incomplete binary panel')
    controls = data[..., 1, :]
    require(np.array_equal(controls[::2], controls[1::2]) and np.array_equal(controls[:, 0], controls[:, 1]),
            'Different controls across siblings or policies')
    candidate = data[..., 0, :].astype(float)
    changes = candidate[:, 1]-candidate[:, 0]
    flips = changes[:, :, 0]
    peer = changes[list(PEERS)]
    transfer = peer[:, :, 1:].mean(axis=2)
    same = changes[:, :, 1:].mean(axis=2)
    primary = _contrast(flips, transfer, draws)
    primary['leave_one_family_pp'] = _families(keys, flips, transfer)
    primary['empty_crossed_draws'] = int(np.count_nonzero(
        ((draws[1] @ (flips == 1).T) == 0).any(1) | ((draws[1] @ (flips == -1).T) == 0).any(1)))
    bounds = primary['paired95_pp']
    recurrence = bounds is not None and bounds[0] > 0 and min(primary['by_source_grid_pp']) > 0
    return dict(transfer=primary, recurrence=recurrence,
                other_grid={k: _contrast(flips, peer[:, :, i], draws) for i, k in enumerate(FINAL)},
                same_opening_transfer=_contrast(flips, same, draws),
                peer_minus_same=_contrast(flips, transfer-same, draws),
                wins=candidate.sum(axis=(0, 2)).astype(int).tolist(),
                controls=controls[::2, 0].sum(axis=(0, 1)).tolist())


def report(mid):
    field, rows, pin = load(mid)
    keys, tables = layout(field, rows)
    draws = resample(keys, draws=DRAWS)
    results = {s: assess(keys, tables[s], draws) for s in SIDES}
    return dict(source=field.receipt, score_pin=pin, ages=[0, MID], draws=DRAWS, cells=len(keys),
                donors=DONORS, peers=[DONORS[j] for j in PEERS], rivals=FINAL,
                primary='Runner opposite-grid transfer change for donor Hard gains minus losses',
                results=results,
                note='Equal weight per donor. Both grids use the same physical lists. Intervals condition '
                     'on these policies. The paired resample keeps both grids and all rivals together per '
                     'registration. The family resample crosses both axes. A missing stratum suppresses '
                     'its interval. A positive association does not identify a causal effect of training.')


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--mid', help='SHA256 of E1148 through-120.json')
    mode.add_argument('--archived', action='store_true', help='Rehearse on signed historical E1027 results')
    args = cli.parse_args()
    print(json.dumps(report(args.mid), sort_keys=True, allow_nan=False))
