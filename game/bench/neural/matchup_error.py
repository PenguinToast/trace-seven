"""E864. Do different Scratch lineages miss the same registered matchups?

Use rounds 0–39 of E851, without the two repeated lessons. Each of four
independent chance streams has a different frozen E849 opening forecaster.
Only the paired statistics see other streams or the eventual winners.

The primary statistic is the covariance of residuals across origins,
averaging the four A × B pairings and weighting formats by game count.
Within-origin pairs and format splits are descriptive. Covariance is in
probability squared. It is neither Brier improvement nor a bound on it.
The bootstrap conditions on the observed learners and placebo permutations.
"""
import numpy as np


ROUNDS, STANDARD, ORDINARY = 40, 161, 430
DRAWS, SHUFFLES, SEED = 4000, 64, 864
SIGNALS = ('raw', 'corp', 'runner')


def _round(rows, rng):
    """One round and format, indexed by matchup, learner and signal."""
    n = len(rows)
    centered = rows - rows.mean(0)
    a0, a1, b0, b1 = centered.transpose(1, 0, 2)
    # Covariance is bilinear. The product of the two origin means
    # includes every cross-origin pairing once with weight 1/4.
    left = np.stack(((a0+a1)/2, a0, b0), axis=1)
    right = np.stack(((b0+b1)/2, a1, b1), axis=1)
    # Use the same shuffled registration indices across signals and
    # comparisons. Unrestricted permutations have zero mean under centering.
    shuffled = np.zeros_like(right)
    for _ in range(SHUFFLES):
        shuffled += right[rng.permutation(n)]
    matched = (left*right).sum(0)/(n-1)
    placebo = (left*shuffled).sum(0)/(SHUFFLES*(n-1))
    return np.stack((matched, placebo), axis=-1)


def _interval(draws):
    return dict(estimate=float(draws[0]), paired95=np.quantile(draws[1:], [.025, .975]).tolist())


def _report(weights, rounds):
    # Keep every pairing and contrast together in the same bootstrap draw.
    draws = np.einsum('dr,rpsm->dpsm', weights, rounds)
    result = {}
    for pair, scores in (('cross', draws[:, 0]), ('within', draws[:, 1:].mean(1)),
                         ('a', draws[:, 1]), ('b', draws[:, 2])):
        result[pair] = {}
        for i, name in enumerate(SIGNALS):
            matched, shuffled = scores[:, i, :].T
            values = dict(matched=_interval(matched), shuffled=_interval(shuffled),
                          minus_shuffled=_interval(matched-shuffled))
            if i:
                values['removed'] = _interval(scores[:, 0, 0]-matched)
            result[pair][name] = values
    return result


def summarize(wins, forecasts):
    """Both arguments use Corp-win orientation, learner order A0,A1,B0,B1.

    wins[round, slot, learner] is binary. forecasts adds a final dimension
    for the Corp and Runner opening probabilities, in that order. Slots
    0 through 160 are Standard. The following 269 are Open.
    """
    y = np.asarray(wins, dtype=np.float64)
    p = np.asarray(forecasts, dtype=np.float64)
    if y.shape != (ROUNDS, ORDINARY, 4) or not ((y == 0) | (y == 1)).all():
        raise ValueError('Expected four binary outcomes per ordinary matchup')
    if p.shape != y.shape+(2,) or not ((0 <= p) & (p <= 1)).all():
        raise ValueError('Expected both opening probabilities per game')
    signals = np.concatenate((y[..., None], y[..., None]-p), axis=-1)
    rng = np.random.default_rng(SEED)
    weights = np.ones((DRAWS+1, ROUNDS))
    weights[1:] = rng.multinomial(ROUNDS, np.full(ROUNDS, 1/ROUNDS), size=DRAWS)
    weights /= ROUNDS
    standard = np.stack([_round(row[:STANDARD], rng) for row in signals])
    opened = np.stack([_round(row[STANDARD:], rng) for row in signals])
    pooled = (STANDARD*standard + (ORDINARY-STANDARD)*opened)/ORDINARY
    return dict(rounds=ROUNDS, games=y.size, draws=DRAWS, shuffles=SHUFFLES, seed=SEED,
                all=_report(weights, pooled), standard=_report(weights, standard),
                open=_report(weights, opened))
