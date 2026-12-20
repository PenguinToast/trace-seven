"""E891. Estimate changes against each player's own lineage and independent peers.

Use the saved E883 and E891 cells on the same development openings. Only the
two endpoint ages enter. A positive gap indicates less gain against a peer.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cross_results import effects
import lineage_field as fixture

DRAWS = 4000
SEED = 891


def contrasts(games, pair):
    """Use Corp outcomes, matching the opponent's identity and age across each change."""
    def means(diagonal):
        def w(i, j):
            return np.mean([games[f'{a}-{i}', f'{b}-{j}'] for a in pair for b in pair
                            if (a == b) == diagonal], axis=0)
        return effects(w(0, 0), w(240, 0), w(0, 240), w(240, 240))

    own, peer = means(True), means(False)
    gap = {k: own[k]-peer[k] for k in own}
    return dict(own=own, peer=peer, own_minus_peer=gap)


def compare(games):
    by_rate = {rate: contrasts(games, pair) for rate, pair in fixture.RATES.items()}
    slow, fast = by_rate['slow'], by_rate['fast']
    pooled = {g: {k: (v + fast[g][k])/2 for k, v in row.items()} for g, row in slow.items()}
    n = fixture.field.SIZE
    # Use the identical multinomial counts across both rates, ages, seats and all policies.
    draws = np.random.default_rng(SEED).multinomial(n, [1/n]*n, size=DRAWS)

    def interval(v):
        lo, hi = np.quantile(draws @ v/n, [.025, .975])
        return [round(100*x, 3) for x in (v.mean(), lo, hi)]

    return {rate: {group: {k: interval(v) for k, v in row.items()} for group, row in data.items()}
            for rate, data in dict(by_rate, pooled=pooled).items()}


def report():
    spec, games = fixture.read()
    wins = {a+'-vs-'+b: sum(rows) for (a, b), rows in games.items()}
    return dict(input=fixture.field.fingerprint(spec), draws=DRAWS, seed=SEED,
                openings=fixture.field.SIZE, reused_games=16*fixture.field.SIZE,
                additional_games=16*fixture.field.SIZE, corp_wins=wins, change=compare(games),
                note='E851 ages 0 to 240. Development only. Percentage points with opening-paired 95% '
                     'percentile intervals, conditional on the four lineages. The gap is own minus '
                     'independent peer gain. It cannot establish a causal effect of training rivals.')


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
