"""Compare each continuing policy to its own starting point on paired deals.

The experimental unit for the optimizer is a learner, with only two
replicates per rate. The intervals here condition on those learners.
Within a fixed development grid a full opening, both rates and every
opponent evaluated on it contribute one paired observation.
"""
import math
from statistics import mean, variance

import circuit_rule
from circuit_rule import LANES, ROUNDS, require
from scorecard import FINAL, SIDES, TRANSFER, Z


def estimate(series, rivals):
    """Equal weight for both fixed grids. Do not treat two siblings as independent deals."""
    n = len(series[0])
    require(n > 1 and len(series) == 2 and len(series[1]) == n and rivals > 0, 'Unbalanced development grids')
    scale = 100 / rivals
    variances = [variance(values) for values in series]
    net = [sum(values) for values in series]
    delta = scale * mean(net) / n
    half = Z * scale * math.sqrt(sum(variances) / n) / 2
    return dict(net_by_grid=net, pp=delta,
                paired95_pp=[delta-half, delta+half] if all(variances) else None)


def series(rows, seat, rivals, through, rule=circuit_rule):
    def score(games, actor):
        keys = [(actor, o) if seat == 'corp' else (o, actor) for o in rivals]
        return [sum(g.winners[k] == seat for k in keys) for g in games]

    cells = {kind: [] for kind in ('base', 'fast')}
    for job in rule.SEEDS:
        for i, lane in enumerate(LANES):
            fields = {n: games['games'] for (k, n), games in rows[job].items() if k == lane}
            require(0 in fields and through in fields, 'Missing baseline or requested checkpoint')
            now = score(fields[through], 'net')
            parent = score(fields[0], 'net')
            hard = score(fields[0], 'hard')
            gains = [b-a for a, b in zip(parent, now, strict=True)]
            cells['fast' if i == rule.TREATMENT[job] else 'base'].append(
                dict(job=job, seed=rule.SEEDS[job][i], lane=lane, rate=rule.rate(job, i),
                     start=sum(parent), end=sum(now), hard=sum(hard), gains=gains))
    return cells


def compare(rows, seat, rivals, through, hours=None, *, rule=circuit_rule):
    arms = series(rows, seat, rivals, through, rule)
    out = {}
    for label, devices in arms.items():
        change = estimate([d['gains'] for d in devices], len(rivals))
        n = sum(len(d['gains']) for d in devices) * len(rivals)
        totals = {k: sum(d[k] for d in devices) for k in ('start', 'end', 'hard')}
        each = [{k: v for k, v in d.items() if k != 'gains'} for d in devices]
        out[label] = dict(games=n, **totals, gain=change, per_learner=each)
        if through and tuple(rivals) in (('hard',), TRANSFER) and n == 288*len(rivals):
            from curve import family_effects
            current, original = [], []
            for device in devices:
                group, lane = rows[device['job']], device['lane']
                original.extend(group[lane, 0]['games'])
                current.extend(group[lane, through]['games'])
            out[label]['families'] = family_effects(current, original, seat, rivals)
        if hours is not None and through == ROUNDS:
            # Each device splits one GPU between the two learners. The
            # concurrent design cannot assign exact kernel time per policy.
            out[label]['gain_pp_per_mean_gpu_hour'] = change['pp']/hours
    gaps = []
    for standard, fast in zip(arms['base'], arms['fast'], strict=True):
        require(standard['job'] == fast['job'] and standard['hard'] == fast['hard'],
                'Different openings or control results')
        gaps.append([y-x for x, y in zip(standard['gains'], fast['gains'], strict=True)])
    out['difference_in_gains'] = estimate(gaps, len(rivals))
    return out


def report(rows, ages, hours=None, *, rule=circuit_rule):
    fields = {r: (r,) for r in FINAL} | {'transfer': TRANSFER}
    require(tuple(rows) == tuple(rule.SEEDS) and (hours is None or math.isfinite(hours) and hours > 0),
            'Changed learners or training clock')
    return {age: {seat: {r: compare(rows, seat, rivals, age, hours, rule=rule) for r, rivals in fields.items()}
                  for seat in SIDES} for age in ages}
