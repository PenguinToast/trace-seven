"""Offline matched transfer diagnostic for the six completed Recent seeds.

Run from game/ with python -B bench/neural/transfer_probe.py [--json].
At +4096 games, does Recent help more on openings where a separate Hard
control plays longer? Use that game's step count, not a learner outcome.
Count all games. Split within seed, seat and opponent, sharing ties at the
median to keep opponents equally weighted. The length contrast is a proxy
for interaction complexity and mixes game duration, tactics and deck effects.

Medium + Guarded is the primary field. The cross check assigns each of
these games using the other rival's control on the same opening to avoid
defining the parent's shortfall by the length of its own comparator.
Hard and Past are separate checks. Durations never determine eligibility.
Intervals are exploratory paired t intervals over six training/deal seeds.
The +16384 follow-up reuses two of those seeds and has no pooled interval.
"""
import argparse
import json
from math import fsum, sqrt
from pathlib import Path
from statistics import mean, median, stdev
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import structure_replicates as study
from outcomes import PATHS


# Freeze the cohorts. No current or confirmation trials enter the analysis.
RUNS = {
    'cloud-recent-e168b': 'attempt-731136f9b21a4004897f85a31f52e874',
    'cloud-recent-e222': 'attempt-4855f1645f244a3a9186555c2997b08f',
    'cloud-recent-e253': 'attempt-0ba7c79c88c343738de9f513fe30fefd',
}
FIELDS = {'medium_guarded': ('medium', 'guarded'), 'past': ('past',), 'hard': ('hard',)}


def long_weights(steps):
    """Equal mass on each side of the control median, independent of row order."""
    require(steps and all(type(n) is int and n > 0 for n in steps), 'Invalid control steps')
    center = median(steps)
    tied = steps.count(center)
    share = (len(steps) / 2 - sum(n > center for n in steps)) / tied if tied else 0.
    return [share if n == center else float(n > center) for n in steps]


def games(rows):
    results = {}
    for row in rows:
        key = row['index'], row['corp'], row['runner']
        require(row['pool'] == 'dev' and key not in results, 'Unexpected panel or duplicate game')
        outcome = row['outcome']
        require('step_cap' not in outcome and f"{outcome['winner']}/{outcome['reason']}" in PATHS,
                'Expected completed, uncapped comparisons')
        results[key] = outcome
    return results


def observations(panels, seat, rivals, n=144, *, cross=False):
    """Join by opening and opponent, never by file order."""
    parent, base, recent = panels
    require(not cross or rivals == FIELDS['medium_guarded'], 'Expected the field pair')
    def key(i, who, rival):
        return (i, who, rival) if seat == 'corp' else (i, rival, who)
    for rival, proxy in zip(rivals, rivals[::-1] if cross else rivals, strict=True):
        steps = [parent[key(i, 'hard', proxy)]['steps'] for i in range(n)]
        for i, w in enumerate(long_weights(steps)):
            ctrl = key(i, 'hard', rival)
            control = parent[ctrl]
            require(control == base[ctrl] == recent[ctrl], 'Changed Hard control')
            initial, a, b = (p[key(i, 'net', rival)] for p in panels)
            aw, bw = a['winner'] == seat, b['winner'] == seat
            def change(reason):
                return ((b['winner'] == 'corp' and b['reason'] == reason)
                        - (a['winner'] == 'corp' and a['reason'] == reason))
            yield w, dict(steps=steps[i], hard_control=control['winner'] == seat,
                          parent=initial['winner'] == seat, base=aw, recent=bw,
                          gained=bw and not aw, lost=aw and not bw,
                          corp_points=change('points'), flatline=change('flatline'))


def contrast(panels, seat, rivals, n=144, *, cross=False):
    rows = list(observations(panels, seat, rivals, n, cross=cross))
    def bucket(weight):
        mass = fsum(weight(w) for w, _ in rows)
        totals = {k: fsum(weight(w)*row[k] for w, row in rows) for k in rows[0][1]}
        steps = totals.pop('steps') / mass
        change = totals['gained'] - totals['lost']
        gap = 100*(totals['parent']-totals['hard_control'])/mass
        return dict(games=mass, mean_control_steps=steps, **totals, pp=100*change/mass, parent_gap_pp=gap)
    short, long = bucket(lambda w: 1-w), bucket(lambda w: w)
    return dict(all=bucket(lambda w: 1), short=short, long=long,
                long_minus_short_pp=long['pp']-short['pp'])


def estimate(values):
    center = mean(values)
    interval = None
    if len(values) == 6 and stdev(values):
        half = 2.570581835636305 * stdev(values) / sqrt(6)
        interval = [center - half, center + half]
    return dict(mean_pp=center, across_seed95_pp=interval, by_seed_pp=values)


def verify(attempt, log, seen):
    spec = study.STUDIES[attempt.parent.name]
    pins = study.plan(attempt.parent, pin=spec.manifest)
    hashes, pending = study.receipts(log, attempt, False)
    require(not pending, 'Missing terminal comparison')
    for seed, numeric in spec.seeds.items():
        left, base = study.arm_data(attempt, pins, hashes, seed, 'base')
        right, recent = study.arm_data(attempt, pins, hashes, seed, 'recent')
        require(left['rollout_hashes'][0] == right['rollout_hashes'][0]
                and left['assignments'] == right['assignments']
                and base[0][:2] == recent[0][:2], 'Changed opening, controls or schedule')
        require(seen.isdisjoint(left['assignments']), 'Reused training assignment')
        seen.update(left['assignments'])
        name = seed + '-pair-base-recent'
        _, _, raw = study.snapshot(attempt, name, hashes[name])
        pairs = {k: dict(base=a[2], recent=b[2])
                 for k, a, b in zip(spec.panels, base, recent, strict=True)}
        end = dict(pairs[spec.panels[-1]], initial=base[0][2])
        study.comparison(json.loads(raw), spec, pins[study.PARENT], seed, 'base', 'recent',
                         left['rollout_hashes'][0], end, intermediate=pairs)
        settings = base[0][1][0]
        common = (pins[study.PARENT], pins[study.RIVAL], spec.source, spec.reference)
        for i in sorted({1, len(base)-1}):
            panels = [games(panel[0]) for panel in (base[0], base[i], recent[i])]
            rows = {seat: {g: contrast(panels, seat, rivals) for g, rivals in FIELDS.items()}
                    for seat in study.SIDES}
            for seat, fields in rows.items():
                fields['cross_check'] = contrast(panels, seat, FIELDS['medium_guarded'], cross=True)
            yield common, spec.panels[i]-study.START, seed, dict(
                deals=settings['deals'], training_seed=numeric, seats=rows)


def summary(rows):
    def total(key):
        return sum(v['all'][key] for v in rows)
    return dict(games=total('games'), gained=total('gained'), lost=total('lost'),
                parent=total('parent'), base=total('base'), recent=total('recent'),
                hard_control=total('hard_control'), corp_points_change=total('corp_points'),
                flatline_change=total('flatline'),
                by_duration={k: estimate([r[k]['pp'] for r in rows]) for k in ('all', 'short', 'long')},
                parent_gap={k: estimate([r[k]['parent_gap_pp'] for r in rows]) for k in ('all', 'short', 'long')},
                long_minus_short=estimate([r['long_minus_short_pp'] for r in rows]))


def report(root):
    seen, cohorts, trials = set(), set(), {}
    for folder, attempt in RUNS.items():
        path = root / folder / attempt
        log = (root/'cloud-pointers-e164'/'after25.log' if folder == 'cloud-recent-e168b'
               else path/'campaign.log')
        for common, budget, seed, row in verify(path, log, seen):
            cohorts.add(common)
            trials.setdefault(budget, {})[seed] = row
    require(len(cohorts) == 1 and {k: len(v) for k, v in trials.items()} == {4096: 6, 16384: 2},
            'Changed parent, source, controls or cohort')
    result = {}
    for budget, seeds in trials.items():
        require(all(len({v[k] for v in seeds.values()}) == len(seeds) for k in ('deals', 'training_seed')),
                'Duplicate seed')
        combined = {seat: {g: summary([v['seats'][seat][g] for v in seeds.values()])
                           for g in (*FIELDS, 'cross_check')}
                    for seat in study.SIDES}
        result[budget] = dict(seeds=seeds, summary=combined)
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    data = report(Path('.neural'))
    if args.json:
        print(json.dumps(data, allow_nan=False))
    else:
        print('Recent minus GRU in pp by Hard-control steps. Ending changes are counts.')
        for budget, block in data.items():
            print(f"+{budget:,} on {', '.join(block['seeds'])}")
            for side, groups in block['summary'].items():
                for group, row in groups.items():
                    short, long = [row['by_duration'][k]['mean_pp'] for k in ('short', 'long')]
                    diff = row['long_minus_short']
                    bounds = diff['across_seed95_pp']
                    ci = 'n/a' if not bounds else f'[{bounds[0]:+.2f}, {bounds[1]:+.2f}]'
                    print(f"{side:6} {group:15} {row['base']:.0f}->{row['recent']:.0f}/{row['games']:.0f} "
                          f"short {short:+.2f} long {long:+.2f} gap {diff['mean_pp']:+.2f} {ci} "
                          f"Corp points {row['corp_points_change']:+.0f} flatline {row['flatline_change']:+.0f}")
