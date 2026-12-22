"""E1300. Sample Runner plans and compute credit on the two decision clocks."""
from random import Random

import numpy as np


def _integer(x):
    return isinstance(x, (int, np.integer)) and not isinstance(x, bool)


def _duration(duration):
    if not _integer(duration) or duration not in (0, 1, 2):
        raise ValueError('Expected a plan duration of 0, 1 or 2 rounds')
    return int(duration)


def _boundary(turn, previous, anchor, duration):
    if turn < 1 or turn < previous:
        raise ValueError('Runner rounds must be positive and nondecreasing')
    return anchor is None or turn >= anchor + duration


class Clock:
    """One private stream per game. Call once per voluntary Runner main menu."""

    def __init__(self, duration, seed):
        self.duration = _duration(duration)
        self.rng = Random(seed)
        self.previous = 0
        self.anchor = None
        self.option = None

    def choose(self, round_number, logp):
        if not _integer(round_number):
            raise ValueError('Expected an integer Runner round')
        turn = int(round_number)
        boundary = _boundary(turn, self.previous, self.anchor, self.duration)
        logp = np.asarray(logp)
        if logp.shape != (4,) or logp.dtype.kind != 'f' or not (logp <= 0).all():
            raise ValueError('Expected four manager log probabilities')
        cumulative = np.exp(logp.astype(np.float64)).cumsum()
        if abs(cumulative[-1]-1) > max(1e-5, 2*np.finfo(logp.dtype).eps):
            raise ValueError('Manager probabilities must sum to one')
        # Hold the option, never the random stream. The next boundary
        # uses the same main-menu ordinal in every duration comparison.
        u = self.rng.random()
        self.previous = turn
        if not boundary:
            return self.option, False, 0.
        self.anchor = turn
        self.option = int(np.searchsorted(cumulative[:3], u*cumulative[-1], side='right'))
        return self.option, True, float(logp[self.option])


def _gae(values, result):
    """Undiscounted, terminal reward only. Input rows define the decision clock."""
    advantage = np.empty(len(values), dtype=np.float64)
    following, carry = float(result), 0.
    for i in range(len(values)-1, -1, -1):
        current = float(values[i])
        carry = following - current + .8*carry
        advantage[i] = carry
        following = current
    return advantage.astype(np.float32), (advantage + values).astype(np.float32)


def credit(turns, options, boundaries, values, manager_values, result, duration):
    """Complete game, eligible Runner mains only. Skip held rows in manager GAE."""
    duration = _duration(duration)
    if isinstance(result, (bool, np.bool_)) or not isinstance(result, (int, float, np.integer, np.floating)) \
            or result not in (-1, 1):
        raise ValueError('Expected a signed terminal Runner result')
    rows = tuple(map(np.asarray, (turns, options, boundaries, values, manager_values)))
    turns, options, boundaries, values, manager_values = rows
    if turns.ndim != 1 or any(row.shape != turns.shape for row in rows):
        raise ValueError('Expected aligned one-dimensional Runner histories')
    if any(v.dtype.kind not in 'iuf' or not np.isfinite(v).all() for v in (values, manager_values)):
        raise ValueError('Expected finite critic values')
    if len(turns) and (turns.dtype.kind not in 'iu' or options.dtype.kind not in 'iu'
                       or not ((options >= 0) & (options < 4)).all()
                       or boundaries.dtype.kind not in 'biu' or not np.isin(boundaries, (0, 1)).all()):
        raise ValueError('Invalid rounds, plan indices or boundaries')
    boundaries = boundaries.astype(bool, copy=False)
    previous, anchor = 0, None
    for i, number in enumerate(turns):
        turn = int(number)
        if boundaries[i] != _boundary(turn, previous, anchor, duration):
            raise ValueError('Boundary disagrees with plan duration')
        if boundaries[i]:
            anchor = turn
        elif options[i] != options[i-1]:
            raise ValueError('Held plan changed between boundaries')
        previous = turn

    advantage, returns = _gae(values, result)
    manager_advantage = np.zeros_like(advantage)
    manager_returns = np.zeros_like(returns)
    manager_advantage[boundaries], manager_returns[boundaries] = _gae(manager_values[boundaries], result)
    return dict(advantage=advantage, returns=returns, manager_advantage=manager_advantage,
                manager_returns=manager_returns)
