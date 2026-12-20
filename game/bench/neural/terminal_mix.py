"""E772. Mix terminal credit into both seats' voluntary PPO advantages.

Operate on complete, independently accepted games before staging. The
terminal residual uses the seat's own pre-action forecast. It never enters
the actor's observations or the critic's training targets.
"""
from copy import copy
from math import isclose, isfinite


MASS = .1
SEATS = ('corp', 'runner')
COUNTS = ('rows', 'voluntary', 'active_games', 'changed', 'flips')
ENERGIES = ('base_squared', 'mixed_squared', 'terminal_squared', 'delta_squared')


def require(ok, message):
    if not ok:
        raise ValueError(message)


def verify(summary, games, decisions):
    """Check a persisted update without loading the learner or the rollout."""
    require(type(games) is int and games > 0 and type(decisions) is int and decisions > 0
            and type(summary) is dict and summary.keys() == {'games', 'mass', *SEATS}
            and type(summary['games']) is int and summary['games'] == games
            and summary['mass'] == MASS, 'Wrong terminal credit recipe or game count')
    for side in SEATS:
        seat = summary[side]
        require(type(seat) is dict and seat.keys() == {*COUNTS, *ENERGIES}
                and all(type(seat[k]) is int and seat[k] >= 0 for k in COUNTS)
                and all(type(seat[k]) is float and isfinite(seat[k]) and seat[k] >= 0 for k in ENERGIES),
                'Incomplete terminal credit evidence for '+side)
        rows, n, active, changed, flips = (seat[k] for k in COUNTS)
        base, mixed, terminal, delta = (seat[k] for k in ENERGIES)
        # The last voluntary row already targets the outcome. Every other
        # change is MASS times the gap between two targets in [-1, 1].
        require(active <= games <= rows and active <= n <= rows and bool(active) == bool(n)
                and flips <= changed <= n-active and bool(changed) == bool(delta)
                and max(base, mixed, terminal) <= 4*n and delta <= changed*(2*MASS+1e-6)**2
                and (changed or base == mixed), 'Inconsistent terminal credit counts for '+side)
        # Squared norm of a convex combination, allowing one FP32 rounding
        # of the stored actor credit. Check all four energies together.
        require(isclose(mixed + (1-MASS)/MASS*delta, (1-MASS)*base + MASS*terminal,
                        rel_tol=1e-6, abs_tol=1e-15), 'Inconsistent terminal credit norms for '+side)
    require(sum(summary[s]['voluntary'] for s in SEATS) == decisions, 'Incomplete terminal decision coverage')


def _seat(seq):
    import numpy as np
    from learning import credit

    n = len(seq.rows)
    require(n and type(seq.result) is int and seq.result in (-1, 1) and seq.value_weights is None
            and seq.behavior is not None and len(seq.behavior) == n
            and all(isinstance(a, np.ndarray) and a.shape == (n,) and a.dtype == np.float32
                    for a in (seq.advantages, seq.returns)), 'Incomplete terminal credit trajectory')
    header = np.asarray([row[:5] for row in seq.rows])
    require(header.shape == (n, 5) and header.dtype.kind in 'iu'
            and header[0, 4] in (0, 1) and np.all(header[:, 4] == header[0, 4])
            and np.all(header[:, 2] >= 0) and np.all(header[:, 2] < header[:, 1])
            and not header[:-1, 3].any() and header[-1, 3] == seq.result,
            'Invalid terminal seat, menu, choice or result')
    logp, values, _ = zip(*seq.behavior, strict=True)
    forecasts = np.asarray((logp, values))
    require(forecasts.shape == (2, n) and forecasts.dtype.kind in 'fiu' and np.isfinite(forecasts).all()
            and np.all(forecasts[0] <= 0) and np.all(np.abs(forecasts[1]) <= 1),
            'Invalid terminal behavior or pre-action forecast')
    # credit() allocates both arrays afresh. Check for double application
    # or a different horizon without modifying either original array.
    ordinary = copy(seq)
    credit(ordinary, .8, .95)
    require(np.array_equal(ordinary.advantages, seq.advantages) and np.array_equal(ordinary.returns, seq.returns),
            'Expected ordinary .8 actor and .95 critic credit')
    use = header[:, 1] > 1
    return SEATS[header[0, 4]], use, seq.result - forecasts[1, use].astype(float)


def adjust(sequences, games, decisions):
    """Replace only actor arrays, after checking every seat and the complete receipt."""
    import numpy as np

    require(type(games) is int and games > 0 and isinstance(sequences, (list, tuple))
            and len(sequences) == 2*games and len({id(s) for s in sequences}) == 2*games,
            'Missing or repeated seat history')
    summary = dict(games=games, mass=MASS)
    for side in SEATS:
        summary[side] = {**dict.fromkeys(COUNTS, 0), **dict.fromkeys(ENERGIES, 0.)}
    replacements = []
    for i, seq in enumerate(sequences):
        try:
            side, use, terminal = _seat(seq)
        except (AttributeError, TypeError, IndexError) as error:
            raise ValueError('Malformed terminal credit trajectory') from error
        if i % 2:
            prior = sequences[i-1]
            require(prior.rows[0][4] != seq.rows[0][4] and prior.result == -seq.result,
                    'Missing opposite seat or contradictory outcome')
        base = seq.advantages[use].astype(float)
        replacement = seq.advantages.copy()
        replacement[use] = (1-MASS)*base + MASS*terminal
        mixed = replacement[use].astype(float)
        delta = mixed - base
        seat = summary[side]
        seat['rows'] += len(use)
        seat['voluntary'] += len(base)
        seat['active_games'] += int(len(base) > 0)
        seat['changed'] += int(np.count_nonzero(delta))
        seat['flips'] += int(np.count_nonzero(base*mixed < 0))
        seat['base_squared'] += float(base @ base)
        seat['mixed_squared'] += float(mixed @ mixed)
        seat['terminal_squared'] += float(terminal @ terminal)
        seat['delta_squared'] += float(delta @ delta)
        replacements.append(replacement)
    verify(summary, games, decisions)
    for seq, replacement in zip(sequences, replacements, strict=True):
        seq.advantages = replacement
    return summary
