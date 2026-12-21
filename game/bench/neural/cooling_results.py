"""E1138 and E1167. Compare .3 with .6 at the Sweep midpoint or its endpoints.

Run cooling_results.py from the operator game directory after both development
grids finish. The primary endpoint is Runner transfer. Hard is diagnostic.
Intervals condition on the policies and the two fixed grids. Challenger counts
include both siblings, but inference and control counts use distinct openings.
"""
import json
from math import sqrt
from pathlib import Path
from statistics import mean, variance
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_growth
import circuit_panels
from curve import family_effects, matched_panels
from scorecard import FINAL, SIDES, TRANSFER, Z
from sweep_rule import require


COLD = Path('.neural/cooling-e1138')
GRIDS = ('sweep-a', 'sweep-b')
LATER = ('sustain-a', 'sustain-b')
RATES = ('3e-6', '6e-6')
FIELDS = {r: (r,) for r in FINAL} | {'transfer': TRANSFER}


def load(*, sustain=False):
    import cooling_trial as trial
    if sustain:
        trial.run(False, sustain=True)
        names, root, update = LATER, trial.SUSTAIN_ROOT, 0
        field = circuit_panels.study(sustain=True)
        origins = trial.regular(field.plan.TARGET/'origins.json').read_bytes()
        parents = field.plan.parents.decode(origins, field.rule.PARENTS)
    else:
        trial.run(False)
        names, root, update = GRIDS, COLD, 120
        field = circuit_panels.study(sweep=True)
    require(tuple(field.rule.SEEDS) == names and field.rule.MID == 120, 'Changed development course')
    grids, provenance = {}, {}
    checkpoints, controls = set(), set()
    for name in names:
        panels, metadata = {}, {}
        shared = None
        for i, lane in enumerate(field.rule.LANES):
            rate = field.rule.rate(name, i)
            require(rate in (3e-6, 6e-6), 'Unexpected training rate')
            label = RATES[rate == 6e-6]
            change, cold, warm, after, before = matched_panels(root/name/lane, field.root/name/f'{lane}-{update}')
            require(change == 'temperature' and cold == dict(warm, temperature=.3)
                    and warm['temperature'] == .6 and warm['deals'] == name+'-dev' and warm['seed'] == 17
                    and warm['checkpoint'] not in checkpoints and warm['games'] == 144 and warm['start'] == 0
                    and warm['past'] == field.plan.PAST_SHA and warm['pool'] == 'dev', 'Changed comparison')
            checkpoints.add(warm['checkpoint'])
            settings = {k: v for k, v in warm.items() if k != 'checkpoint'}
            if shared is None:
                shared = settings
                block = set(warm['controls'].values())
                require(len(block) == 4 and None not in block and controls.isdisjoint(block),
                        'Missing or reused grid controls')
                controls.update(block)
            require(settings == shared and label not in panels, 'Different sibling controls or duplicate rate')
            panels[label] = before, after
            if sustain:
                parent = parents[name][lane]
                require(parent['checkpoint'] == warm['checkpoint'] and parent['rate'] == rate,
                        'Changed Sweep parent')
                seed = parent['seed']
            else:
                seed = field.rule.SEEDS[name][i]
            metadata[label] = dict(lane=lane, seed=seed, checkpoint=warm['checkpoint'])
        grids[name], provenance[name] = panels, metadata
    return grids, provenance


def alignment(grids, names=GRIDS):
    """Check every sibling and temperature against one reference per grid."""
    def signature(game):
        return (game.labels, game.lists, game.identities,
                {k: v for k, v in game.winners.items() if 'net' not in k})

    require(set(grids) == set(names), 'Missing development grid')
    for panels in grids.values():
        require(set(panels) == set(RATES), 'Missing learning rate')
        reference = panels[RATES[0]][0]
        require(len(reference) == len({g.families for g in reference}) == 144
                and all(len({g.families[i] for g in reference}) == 12 for i in (0, 1)),
                'Expected a full family grid')
        expected = list(map(signature, reference))
        for before, after in panels.values():
            require(all(list(map(signature, games)) == expected for games in (before, after)),
                    'Unmatched sibling openings or Hard controls')


def interval(series, rivals):
    if len(series) == 2:
        return circuit_growth.estimate(series, rivals)
    values, = series
    pp = 100*mean(values)/rivals
    half = 100*Z*sqrt(variance(values)/len(values))/rivals
    return dict(net_by_grid=[sum(values)], pp=pp, paired95_pp=[pp-half, pp+half] if half else None)


def summary(grids, seat, rivals):
    """Collapse rivals and average siblings within each opening before the paired interval."""
    def key(actor, rival):
        return (actor, rival) if seat == 'corp' else (rival, actor)

    series, control_series = [], []
    n = before = after = gained = lost = hard = 0
    caps = [0, 0]
    for panels in grids.values():
        changes, gaps = [], []
        for opening in zip(*[zip(*p, strict=True) for p in panels.values()], strict=True):
            delta = gap = 0
            for rival in rivals:
                h = opening[0][0].winners[key('hard', rival)] == seat
                hard += h
                k = key('net', rival)
                for old, new in opening:
                    a, b = old.winners[k] == seat, new.winners[k] == seat
                    caps[0] += k in old.capped
                    caps[1] += k in new.capped
                    n += 1
                    before += a
                    after += b
                    gained += b and not a
                    lost += a and not b
                    delta += b-a
                    gap += b-h
            changes.append(delta/len(opening))
            gaps.append(gap/len(opening))
        series.append(changes)
        control_series.append(gaps)
    openings = sum(map(len, series))
    return dict(games=n, openings=openings, before=before, after=after, gained=gained, lost=lost,
                caps=caps, hard_control=dict(games=openings*len(rivals), wins=hard),
                gain=interval(series, len(rivals)), after_minus_hard=interval(control_series, len(rivals)))


def compare(grids, seat, rivals):
    pooled = summary(grids, seat, rivals)
    by_grid = {name: summary({name: grids[name]}, seat, rivals) for name in grids}
    by_rate = {r: summary({name: {r: grids[name][r]} for name in grids}, seat, rivals) for r in RATES}
    learners = {name: {r: summary({name: {r: grids[name][r]}}, seat, rivals) for r in RATES}
                for name in grids}
    old, new = ([g for panels in grids.values() for pair in panels.values() for g in pair[i]]
                for i in (0, 1))
    families = family_effects(new, old, seat, rivals)
    omit_pp = {}
    for axis, data in families.items():
        omit_pp[axis] = {name: 100*(pooled['after']-pooled['before']-v['after']+v['before'])
                         / (pooled['games']-v['games']) for name, v in data['families'].items()}
    return dict(pooled=pooled, by_grid=by_grid, by_rate=by_rate, learners=learners,
                omit_one_family_pp=omit_pp)


def primary(rows):
    runner = rows['runner']
    target = runner['transfer']
    ci = target['pooled']['gain']['paired95_pp']
    rivals = [r for r in TRANSFER if runner[r]['pooled']['gain']['pp'] > 0]
    caps = sum(sum(rows[s][r]['pooled']['caps']) for s in SIDES for r in FINAL)
    checks = dict(positive_lower=ci is not None and ci[0] > 0,
                  both_grids=all(v['gain']['pp'] > 0 for v in target['by_grid'].values()),
                  both_rates=all(v['gain']['pp'] > 0 for v in target['by_rate'].values()),
                  two_rivals=len(rivals) >= 2, no_caps=caps == 0)
    return dict(endpoint='runner transfer', improved_rivals=rivals, caps=caps,
                checks=checks, passed=all(checks.values()))


def interactions(grids, names=GRIDS):
    """E1145. Exploratory difference in temperature gains, slower minus faster.

    Contrast both siblings, both temperatures and all included rivals within
    each opening. The rates are labels of continuing lineages. Their starting
    weights differ. This cannot identify a causal effect of learning rate.
    """
    alignment(grids, names)
    rows = {}
    for seat in SIDES:
        rows[seat] = {}
        for label, rivals in {**FIELDS, 'medium_guarded': ('medium', 'guarded')}.items():
            def wins(game):
                return sum(game.winners[('net', r) if seat == 'corp' else (r, 'net')] == seat
                           for r in rivals)

            series = []
            for name in names:
                siblings = grids[name]
                slow = zip(*siblings[RATES[0]], strict=True)
                fast = zip(*siblings[RATES[1]], strict=True)
                deltas = [wins(b)-wins(a)-wins(d)+wins(c)
                          for (a, b), (c, d) in zip(slow, fast, strict=True)]
                series.append(deltas)
            rows[seat][label] = interval(series, len(rivals))
    return rows


def analyze(grids):
    alignment(grids)
    rows = {seat: {k: compare(grids, seat, rivals) for k, rivals in FIELDS.items()} for seat in SIDES}
    return dict(primary=primary(rows), rows=rows)


def replicate(grids):
    """E1167. Only the lower-rate pair enters the primary strength comparison."""
    alignment(grids, LATER)
    rows = {seat: {k: compare(grids, seat, rivals) for k, rivals in FIELDS.items()} for seat in SIDES}
    runner = rows['runner']
    rate = RATES[0]
    target = runner['transfer']['by_rate'][rate]
    gain = target['gain']
    ci = gain['paired95_pp']
    rivals = [k for k in TRANSFER if runner[k]['by_rate'][rate]['gain']['pp'] > 0]
    caps = sum(sum(rows[s][r]['pooled']['caps']) for s in SIDES for r in FINAL)
    require(target['games'] == 864 and target['openings'] == 288, 'Incomplete replication')
    checks = dict(positive_lower=ci is not None and ci[0] > 0,
                  both_grids=all(n > 0 for n in gain['net_by_grid']),
                  two_rivals=len(rivals) >= 2, no_caps=caps == 0)
    primary = dict(endpoint='lower-rate Runner transfer', improved_rivals=rivals, caps=caps,
                   checks=checks, passed=all(checks.values()))
    return dict(primary=primary, rows=rows, interaction=interactions(grids, LATER))


def report(*, sustain=False):
    if sustain:
        grids, metadata = load(sustain=True)
        return dict(before=.6, after=.3, learners=metadata, **replicate(grids))
    grids, metadata = load()
    return dict(before=.6, after=.3, learners=metadata, **analyze(grids))


if __name__ == '__main__':
    import argparse
    cli = argparse.ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument('--interaction', action='store_true', help='Separate exploratory comparison by rate')
    mode.add_argument('--sustain', action='store_true', help='Replicate using the later Sweep policies')
    args = cli.parse_args()
    print(json.dumps(interactions(load()[0]) if args.interaction else report(sustain=args.sustain), allow_nan=False))
