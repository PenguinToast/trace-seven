"""E1119. Check both merged policies against matched solo parents and each other."""
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_growth
from curve import family_effects, matched_panels
from dual_report import require
import rms_merge as trial
from scorecard import FINAL, SIDES, TRANSFER


def field():
    times = trial.run(False, False)
    source = trial.cp.study(sweep=True)
    groups = []
    for name, fast in trial.sweep_rule.TREATMENT.items():
        root = trial.ROOT/name
        originals = source.root/name
        parent = originals/f'lane{1-fast}-0'
        _, _, _, other, base = matched_panels(originals/f'lane{fast}-0', parent)
        arms = {method: matched_panels(root/method, parent)[3] for method in trial.MODES}
        groups.append(dict(base=base, fast=other, **arms))
    return times, groups


def contrast(groups, seat, rivals):
    def keys(pilot):
        return [(pilot, o) if seat == 'corp' else (o, pilot) for o in rivals]

    def count(g, pilot='net'):
        return sum(g.winners[k] == seat for k in keys(pilot))

    names = ('base', 'fast', 'mean', 'rms')
    scores = {k: [[count(g) for g in group[k]] for group in groups] for k in names}
    controls = [[count(g, 'hard') for g in group['base']] for group in groups]
    caps = {k: sum(p in d.capped for grid in groups for d in grid[k] for p in keys('net')) for k in names}
    require(all(all(count(d, 'hard') == h for d, h in zip(grid[k], totals, strict=True))
                for grid, totals in zip(groups, controls, strict=True) for k in names), 'Different controls')
    wins = {k: sum(map(sum, s)) for k, s in scores.items()}
    result = dict(wins=wins, caps=caps, hard_wins=sum(map(sum, controls)),
                  games=sum(map(len, controls))*len(rivals))

    def delta(left, right):
        paired = [[x-y for x, y in zip(a, b, strict=True)]
                  for a, b in zip(scores[left], scores[right], strict=True)]
        return circuit_growth.estimate(paired, len(rivals))

    scores['parent_mean'] = [[(x+y)/2 for x, y in zip(a, b, strict=True)]
                             for a, b in zip(scores['base'], scores['fast'], strict=True)]
    for method in trial.MODES:
        result[method] = {label: delta(method, label) for label in ('base', 'fast', 'parent_mean')}
    result['rms']['mean'] = delta('rms', 'mean')
    return result


def screen(rows):
    primary = rows['runner']['transfer']
    effect = primary['rms']['mean']
    positive = effect['paired95_pp'] and effect['paired95_pp'][0] > 0
    replicated = all(g > 0 for g in effect['net_by_grid'])
    rivals = [r for r in TRANSFER if rows['runner'][r]['rms']['mean']['pp'] > 0]
    beats_parents = all(primary['rms'][k]['pp'] > 0 for k in ('base', 'fast'))
    caps = any(any(d['transfer']['caps'].values()) or any(d['hard']['caps'].values()) for d in rows.values())
    return dict(primary='Runner transfer, RMS minus equal average', both_grids=replicated,
                better_rivals=rivals, above_both_parents=beats_parents, caps=caps,
                investigate=bool(positive and replicated and len(rivals) >= 2 and beats_parents and not caps),
                review_corp=rows['corp']['transfer']['rms']['mean']['pp'] < 0)


def report():
    times, groups = field()
    rivals = {r: (r,) for r in FINAL} | dict(transfer=TRANSFER)
    rows = {seat: {name: contrast(groups, seat, opp) for name, opp in rivals.items()} for seat in SIDES}
    combined = {k: [g for group in groups for g in group[k]] for k in trial.MODES}
    families = {seat: {name: family_effects(combined['rms'], combined['mean'], seat, rivals[name])
                       for name in ('transfer', 'hard')} for seat in SIDES}
    return dict(times=times, rows=rows, screen=screen(rows), rms_minus_mean_families=families)


if __name__ == '__main__':
    print(json.dumps(report(), sort_keys=True, allow_nan=False))
