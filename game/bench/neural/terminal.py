"""Post-rollout critic experiment. Callers select ordinary learner seats only."""
from collections import Counter
import math
from numbers import Real

import numpy as np


BANDS = ('0-19', '20-79', '80+')
SEATS = ('corp', 'runner')


def _check(seq):
    n = len(seq.rows)
    if (not n or isinstance(seq.result, bool) or seq.result not in (-1, 1)
            or seq.behavior is None or len(seq.behavior) != n
            or any(not isinstance(a, np.ndarray) or a.shape != (n,) or a.dtype.kind != 'f'
                   or not np.isfinite(a).all() for a in (seq.returns, seq.advantages))
            or np.shares_memory(seq.returns, seq.advantages)):
        raise ValueError('Apply credit() to one complete seat trajectory first')
    seat = seq.rows[0][4] if len(seq.rows[0]) >= 5 else None
    if seat not in (0, 1) or np.any(np.abs(seq.returns) > 1):
        raise ValueError('Invalid seat or value target')
    for row, behavior in zip(seq.rows, seq.behavior, strict=True):
        if len(row) < 5 or row[4] != seat or row[1] < 1:
            raise ValueError('Invalid menu or mixed deciding seats')
        if len(behavior) < 2 or not -1 <= float(behavior[1]) <= 1:
            raise ValueError('Invalid pre-action win value')
    return SEATS[int(seat)]


def blend(seq, weight):
    """Mix the terminal result into each completed lambda return once, in place.

    Call after credit() and before staging. Forced prompts also train the
    critic. There is no recursion here and actor advantages stay frozen.
    """
    if isinstance(weight, bool) or not isinstance(weight, Real) or not 0 <= weight <= 1:
        raise ValueError('Terminal weight must be finite and in [0,1]')
    _check(seq)
    if weight == 1:
        seq.returns.fill(seq.result)
    elif weight:
        seq.returns += float(weight) * (float(seq.result) - seq.returns)


def diagnostics(sequences):
    """Summarize pre-action forecasts by number of *later* voluntary decisions.

    Each supplied trajectory represents one seat in one complete deal. The
    last voluntary decision has zero remaining. Forced prompts neither count
    nor advance the clock, so all-forced trajectories contribute no games.
    Average each statistic within a game and then across games in that band.
    Bias is forecast minus outcome on the probability scale. Take the square
    root of the game-averaged mean squared advantage. Empty bands report
    zero games and decisions and null statistics, including for absent seats.
    """
    totals = {seat: {band: Counter() for band in BANDS} for seat in SEATS}
    for seq in sequences:
        seat = totals[_check(seq)]
        remaining = 0
        game = [[0, 0., 0., 0.] for _ in BANDS]
        outcome = float(seq.result)
        for row, behavior, advantage in zip(reversed(seq.rows), reversed(seq.behavior),
                                            seq.advantages[::-1], strict=True):
            if row[1] == 1:
                continue
            group = game[0 if remaining < 20 else 1 if remaining < 80 else 2]
            remaining += 1
            error = .5 * (float(behavior[1]) - outcome)
            group[0] += 1
            group[1] += error * error
            group[2] += error
            group[3] += float(advantage) ** 2
        for band, (n, brier, bias, squared) in zip(BANDS, game, strict=True):
            if n:
                record = seat[band]
                record['games'] += 1
                record['count'] += n
                record['brier'] += brier / n
                record['bias'] += bias / n
                record['squared'] += squared / n
    for seat in totals.values():
        for band, record in seat.items():
            n = record['games']
            seat[band] = dict(games=n, count=record['count'],
                              brier=record['brier'] / n if n else None,
                              bias=record['bias'] / n if n else None,
                              advantage_rms=math.sqrt(record['squared'] / n) if n else None)
    return totals
