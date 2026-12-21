"""E949. Panel sensitivity with fixed registrations, weights and scoring protocol.

Run python -IB bench/neural/opening_noise.py from the operator game directory.
Only two development reports. No new games, model loads or confirmation access.
"""
import json
from math import sqrt
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import identity_transfer as grid
from circuit_rule import ROUNDS, require
from scorecard import FINAL, TRANSFER, SIDES


RELAY = '690df80d79d400018e6db4aa4810347ec0d6383f9115547e43d494b725c2738d'
STRIDE = '2d1eac819af944f089ae55ee1a3168fec1df3961abe9967e4e510722cd9ca1a3'


def panel(pairs, seat, rivals):
    """Keep both learners and every rival on the same opening in one cluster.

    Half the squared difference of two exchangeable independent draws estimates
    the conditional variance for that registration. Scale to a panel mean only
    under independence across registration pairs. Units are percentage points.
    """
    require(seat in SIDES and rivals and len(set(rivals)) == len(rivals)
            and set(rivals) <= set(FINAL), 'Unknown seat or duplicated opponent')
    flips = changed = unchanged = 0
    joint = separate = score = gap = 0
    totals = [[0, 0], [0, 0]]
    sizes = []
    for old, new in pairs:
        keys = old[0]['games'].keys()
        sizes.append(len(keys))
        for key in keys:
            # Each vector contains changes in total wins over the chosen opponents.
            x = y = control = 0
            for r in rivals:
                def results(snapshot):
                    a, b = (entry['games'][key] for entry in snapshot)
                    h = grid.won(a, seat, r, 'hard')
                    require(h == grid.won(b, seat, r, 'hard'), 'Different controls within a deal')
                    return grid.won(a, seat, r), grid.won(b, seat, r), h
                (a, b, h), (c, d, j) = results(old), results(new)
                totals[0][0] += a+b
                totals[0][1] += h
                totals[1][0] += c+d
                totals[1][1] += j
                flips += abs(c-a)+abs(d-b)
                unchanged += abs(a-b)+abs(c-d)
                changed += abs(a-d)+abs(c-b)
                x += c-a
                y += d-b
                control += j-h
            score += ((x+y)/2)**2
            gap += ((x+y)/2-control)**2
            joint += (x-y)**2
            separate += x*x+y*y
    require(len(sizes) == 2 and sizes[0] == sizes[1] > 0, 'Unbalanced grid sizes')
    n = sum(sizes)*len(rivals)

    def se(squares):
        return 100*sqrt(squares/2)/n

    return dict(games_per_panel=2*n, controls_per_panel=n, outcomes=totals, redraw_flips=flips,
                sibling_disagreements_same=unchanged, sibling_disagreements_fresh=changed,
                score_se=se(score), minus_hard_se=se(gap), paired_sibling_se=se(joint),
                separate_sibling_se=se(separate),
                paired_over_separate_variance=joint/separate if separate else None)


def report():
    first, second = grid.panels.study(relay=True), grid.panels.study(stride=True)
    require(first.plan.REFERENCE == second.plan.REFERENCE and first.plan.PAST_SHA == second.plan.PAST_SHA
            and first.rule.SEEDS.keys().isdisjoint(second.rule.SEEDS), 'Changed scorer or reused openings')
    before, controls = grid.read(first, ROUNDS, RELAY)
    after, fresh = grid.read(second, 0, STRIDE)
    require(len(controls) == len(fresh) == 8 and controls.isdisjoint(fresh), 'Overlapping controls')
    pairs = grid.paired_grids(before, after, 0)
    require(all(len(old[0]['games']) == 144 for old, _ in pairs), 'Wrong development grid')
    groups = {name: (name,) for name in FINAL} | {'transfer': TRANSFER}
    return {s: {name: panel(pairs, s, rivals) for name, rivals in groups.items()} for s in SIDES}


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
