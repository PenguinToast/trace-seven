"""Compare unaided planning policies by learner, opening, seat and compute.

Use the CPU evaluator's environment. Default reads only the original starts.
Use --through 120 or 240 for scored candidates. --ordinary reports scaling
alone until both planning waves at the same milestone have finished.
"""
import argparse
import json
from math import isfinite
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import digest, regular, require
import cache_strength
import circuit_growth
import fork_panels as field
import fork_plan
import fork_receipt
from scorecard import FINAL, TRANSFER, SIDES
from traverse_rule import rate, LANES, SEEDS, MID, ROUNDS


JOBS = tuple(SEEDS)
ARMS = ('ordinary', 'single', 'paired')
METRICS = {'transfer': TRANSFER, **{r: (r,) for r in FINAL}}
LEARNERS = [(job, slot) for job in JOBS for slot in range(2)]


def ordinary(through):
    study = field.panels.study(traverse=True)
    root = study.plan.TARGET/field.fork_assignment.ATTEMPT
    raw = regular(study.root/f'through-{through}.json')
    published = json.loads(raw.read_bytes())
    require(published['reference'] == study.reference()
            and published['linux_reference'] == study.plan.REFERENCE
            and (through or digest(raw) == field.fork_assignment.START), 'Changed ordinary evaluator')
    points, hours = field.panels.weights(root, through, study)
    rows = {}
    for job in JOBS:
        controls, group = field.panels.grid(job, points, published['reference'], False, study)
        readings = {f'{lane}-{age}': dict(sha=r['sha'], seconds=r['seconds'])
                    for (lane, age), r in group.items()}
        require(controls == published['controls'][job] and readings == published['panels'][job],
                'Unverified ordinary panel')
        rows[job] = group
    ages = [t for t in field.panels.AGES if t <= through]
    growth = circuit_growth.report(rows, ages, hours, rule=study.rule)
    require(json.loads(json.dumps(growth, allow_nan=False)) == published['growth']
            and hours == published['mean_gpu_hours_per_learner'], 'Different ordinary results')
    return rows, digest(raw)


def combine(base, waves, age):
    """A and B have opposite treatment order. Pair by learner before sorting decks."""
    require(tuple(base) == JOBS and len(waves) in (0, 2), 'Missing grid or planning arm')
    result = {'parent': {}, **({ARMS[0]: {}} if age else {})}
    if waves:
        require(age in (MID, ROUNDS) and all(tuple(table) == JOBS for table in waves), 'Wrong wave grids')
        result.update({k: {} for k in ARMS[1:]})
    seen = set()
    for job in JOBS:
        order = fork_receipt.ORDER[job]
        origin = base[job][LANES[0], 0]['games']
        require(len(origin) == 144, 'Wrong development opening count')
        for lane in LANES:
            parent = base[job][lane, 0]
            entries = {'parent': parent}
            if age:
                entries['ordinary'] = base[job][lane, age]
            for w, wave in enumerate(waves):
                require(wave[job][lane, 0] == parent, 'Unmatched starting checkpoint or outcomes')
                entries[order[w]] = wave[job][lane, age]
            for arm, row in entries.items():
                require(row['sha'] not in seen, 'Repeated comparison checkpoint')
                seen.add(row['sha'])
                for a, b in zip(origin, row['games'], strict=True):
                    require((a.labels, a.identities, a.lists) == (b.labels, b.identities, b.lists)
                            and {k: v for k, v in a.winners.items() if 'net' not in k}
                            == {k: v for k, v in b.winners.items() if 'net' not in k},
                            'Unmatched opening or control')
                result[arm].setdefault(job, {})[lane, 0] = row
    return result


def clocks(reports):
    """Attribute the whole elapsed GPU clock to one arm, exactly once per device."""
    require(len(reports) in (1, 3), 'Incomplete study clocks')
    output = {}
    for i, report in enumerate(reports):
        require(report['games'] == 4*ROUNDS*432 and tuple(d['job'] for d in report['devices']) == JOBS,
                'Unmatched device report')
        for device in report['devices']:
            job = device['job']
            method = 'ordinary' if not i else fork_receipt.ORDER[job][i-1]
            bucket = output.setdefault(method, {})
            require(job not in bucket and device['games'] == 2*ROUNDS*432, 'Duplicate or short device clock')
            seconds = None if device['resumed'] else device['totals']['seconds']
            require(seconds is None or isfinite(seconds) and seconds > 0, 'Bad device clock')
            bucket[job] = dict(seconds=seconds, games=device['games'], decisions=device['decisions'],
                               games_h=device['games']*3600/seconds if seconds else None,
                               decisions_s=device['decisions']/seconds if seconds else None)
    summary = {}
    for arm, devices in output.items():
        require(devices.keys() == SEEDS.keys(), 'Unpaired GPU clocks')
        times = [d['seconds'] for d in devices.values()]
        seconds = sum(times) if all(times) else None
        summary[arm] = dict(devices=devices, hours_per_learner=seconds/14400 if seconds else None)
    return summary


def effect(rows, crossed):
    """Rows are per-opening win fractions or fractions per mean learner GPU-hour."""
    require(rows.shape == (4, 144) and np.isfinite(rows).all(), 'Incomplete paired comparison')
    grids = rows.reshape(2, 2, 144).sum(axis=1)
    paired = circuit_growth.estimate(grids.tolist(), 2)
    family = 100*rows.mean(0)
    low, high = np.quantile(crossed @ family, [.025, .975])
    per_rate = {}
    for i, (job, slot) in enumerate(LEARNERS):
        per_rate.setdefault(str(rate(job, slot)), []).append(i)
    require(len(per_rate) == 2 and all(len(x) == 2 for x in per_rate.values()), 'Unbalanced rates')
    return dict(pp=paired['pp'], paired95=paired['paired95_pp'], family95=[float(low), float(high)],
                by_seed={str(SEEDS[j][s]): float(rows[i].mean()*100) for i, (j, s) in enumerate(LEARNERS)},
                by_rate={r: float(rows[ix].mean()*100) for r, ix in per_rate.items()})


def contrast(rates, crossed, age, times):
    values = {arm: rows for arm, rows in rates.items() if arm != 'hard_control'}
    control = rates['hard_control']
    changes = {arm+'_minus_hard_control': rows-control for arm, rows in values.items()}
    per_hour = {}
    for arm in ARMS:
        if arm not in rates:
            continue
        gain = rates[arm]-rates['parent']
        changes[arm+'_minus_parent'] = gain
        hours = times.get(arm, {}).get('hours_per_learner')
        if hours:
            per_hour[arm] = gain/hours
    for a, b in (('paired', 'single'), ('paired', 'ordinary'), ('single', 'ordinary')):
        if a in values and b in values:
            changes[a+'_minus_'+b] = values[a]-values[b]
            if a in per_hour and b in per_hour:
                per_hour[a+'_minus_'+b] = per_hour[a]-per_hour[b]
    estimates = {k: effect(v, crossed) for k, v in changes.items()}
    per_game = {arm: estimates[arm+'_minus_parent']['pp']*100000/(age*432)
                for arm in ARMS if arm in rates}
    return dict(changes_pp=estimates, gain_pp_per_100k_games=per_game,
                gain_pp_per_mean_gpu_hour={k: effect(v, crossed) for k, v in per_hour.items()})


def aligned(groups):
    arms = {}
    keys = None
    for arm, observations in groups.items():
        geometry, data = cache_strength.align(observations, [0], allow_caps=True)
        require(keys is None or keys == geometry, 'Different registration pairs')
        keys = geometry
        arms[arm] = {side: data[side][:, 0, :, 0, :] for side in SIDES}
        if arm == 'parent':
            arms['hard_control'] = {side: data[side][:, 0, :, 1, :] for side in SIDES}
    return keys, arms


def analyze(groups, age, times):
    keys, arms = aligned(groups)
    _, sample = cache_strength.resample(keys, draws=8000)
    scores = {}
    for side in SIDES:
        scores[side] = {}
        for label, rivals in METRICS.items():
            indices = [FINAL.index(r) for r in rivals]
            wins, rates = {}, {}
            for name, table in arms.items():
                vals = table[side][:, :, indices]
                # The Hard control is identical across siblings. Count it once.
                if name == 'hard_control':
                    require(np.array_equal(vals[::2], vals[1::2]), 'Different same-seat controls')
                counted = vals[::2] if name == 'hard_control' else vals
                wins[name] = dict(wins=int(counted.sum()), n=counted.size)
                rates[name] = vals.mean(2)
            scores[side][label] = dict(totals=wins, **contrast(rates, sample, age, times))
    return scores


def report(age, *, only_ordinary=False):
    require(age in field.panels.AGES, 'Wrong age')
    base, pin = ordinary(age)
    waves, evidence, devices = [], dict(ordinary=pin), []
    if age == ROUNDS:
        app = field.panels.study(traverse=True)
        devices.append(app.results.report(app.plan.TARGET/field.fork_assignment.ATTEMPT))
    if age and not only_ordinary:
        field.fork_progress.report(1)
        for wave in range(2):
            _, app, attempt = field.study(wave)
            actual, observations = field.evaluate(wave, age)
            proof = regular(app.root/f'through-{age}.json')
            require(json.loads(proof.read_bytes()) == actual, 'Unverified panel')
            evidence[fork_plan.GROUPS[wave]] = digest(proof)
            waves.append(observations)
            if age == ROUNDS:
                devices.append(app.results.report(attempt))
    groups = combine(base, waves, age)
    times = clocks(devices) if devices else {}
    evaluation = {}
    for arm, grid in groups.items():
        rows = [r for unit in grid.values() for r in unit.values()]
        evaluation[arm] = dict(panel_seconds=sum(r['seconds'] for r in rows),
                               caps=sum(len(g.capped) for r in rows for g in r['games']))
    return dict(updates=age, games_per_learner=432*age, inputs=evidence, evaluation=evaluation,
                training=times, scores=analyze(groups, age, times))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--through', type=int, choices=field.panels.AGES, default=0)
    cli.add_argument('--ordinary', action='store_true')
    args = cli.parse_args()
    print(json.dumps(report(args.through, only_ordinary=args.ordinary), sort_keys=True, allow_nan=False))
