"""E1338. Couple the extra continuation to already sampled ordinary moves.

Offline learning only. No shadow outcome, choice, or reconstructed draw
is available to the acting policy. Build one table per verified game.
"""
from collections import Counter
from copy import deepcopy

import numpy as np

from actor_drift import cuts, DRAWS
from checkpoint_window import require
from fork_race import bucket, identities


def masses(menus):
    """One exact arena cut calculation per ragged group. Padding has zero mass."""
    require(len(menus) > 0 and all(m.ndim == 1 and m.dtype == np.float32 and len(m) > 1
                                    and np.isfinite(m).all() for m in menus), 'Invalid log probabilities')
    x = np.full((len(menus), max(map(len, menus))), -np.inf, np.float32)
    for i, menu in enumerate(menus):
        x[i, :len(menu)] = menu
    require(np.max(np.abs(np.exp(x).sum(1)-1)) < 1e-4, 'Invalid menu normalization')
    return np.diff(cuts(x), axis=1)/DRAWS


def conditional(p, chosen, rng):
    """Unit exponential clocks conditioned on the observed winners.

    The first arrival T has rate sum(p) = 1 and is independent of the
    winner. Each losing clock has a fresh independent residual lifetime.
    Scale back to unit rates so that a different menu can use the same
    draws. Zero-probability moves keep an unconstrained unit exponential.
    """
    n = len(p)
    require(n > 0 and p.ndim == 2 and np.all(p >= 0) and
            np.allclose(p.sum(1), 1., rtol=0, atol=1e-12) and chosen.shape == (n,)
            and chosen.dtype.kind in 'iu' and np.all((0 <= chosen) & (chosen < p.shape[1]))
            and np.all(p[np.arange(n), chosen] > 0), 'Impossible live choice')
    draws = rng.standard_exponential(p.shape)
    draws[np.arange(n), chosen] = 0.
    clocks = draws+p*rng.standard_exponential((n, 1))
    require(np.isfinite(clocks).all() and (clocks > 0).all(), 'Invalid race time')
    return clocks


def address(row, visits):
    """Use seat-visible pre-choice facts only. Skip forced menus in both arms."""
    n, a = map(int, row[:2])
    require(row.dtype == np.dtype('<i2') and n > 0 and a > 1 and len(row) == 52+n*33+a*36
            and int(row[4]) in (0, 1), 'Invalid compact decision')
    key = (int(row[4]), bucket(row[4:52]))
    serial = visits[key]
    visits[key] += 1
    return (key, serial), tuple(identities(row[52+32*n:-n].reshape(a, 36)))


class Coupling:
    """Reuse matching clocks across plans. New moves receive independent clocks."""
    def __init__(self, rng):
        self.live, self.extra = Counter(), Counter()
        self.rng = rng
        self.times = {}
        self.started = False

    def restart(self):
        """Start a private suffix. Only outer time entries are popped by choose."""
        require(not self.started and not self.extra, 'Already consumed live clocks')
        fresh = Coupling(deepcopy(self.rng))
        fresh.times = self.times.copy()
        return fresh

    def record(self, rows, logp):
        require(not self.started and len(rows) == len(logp) and
                all(row[1] == len(menu) for row, menu in zip(rows, logp, strict=True)),
                'Wrong or late live menus')
        if not len(rows):
            return
        p = masses(logp)
        chosen = np.asarray([row[2] for row in rows])
        for row, draws in zip(rows, conditional(p, chosen, self.rng), strict=True):
            key, labels = address(row, self.live)
            self.times[key] = dict(zip(labels, draws[:len(labels)], strict=True))

    def choose(self, row, p):
        """p is the unpadded portion of a row returned by masses()."""
        self.started = True
        require(p.shape == (int(row[1]),) and np.all(p >= 0) and p.sum() == 1.,
                'Invalid supplementary probabilities')
        key, labels = address(row, self.extra)
        shared = self.times.pop(key, {})
        draws = self.rng.standard_exponential(len(labels))
        for j, label in enumerate(labels):
            if label in shared:
                draws[j] = shared[label]
        require(np.isfinite(draws).all() and (draws > 0).all(), 'Invalid shared race')
        return int(np.argmax(p/draws))
