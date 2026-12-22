"""E1338. Train a two-round policy target from one live and one extra action.

Isolated research components. Only the audited ordinary trajectory enters
the learner. The extra continuation supplies one scalar for one policy row.
"""
from dataclasses import dataclass

import numpy as np
import torch

from actor_drift import DRAWS, cuts
from checkpoint_window import require
from plan_features import main_menu


@dataclass(frozen=True)
class Fork:
    live: int
    extra: int
    mass: float
    old: tuple[float, float]


def counts(logp):
    """Counts for the actual arena._sample distribution, with legal menus only."""
    require(logp.ndim == 1 and logp.dtype == np.float32 and len(logp) > 1 and
            np.isfinite(logp).all() and abs(np.exp(logp).sum()-1) < 1e-4, 'Invalid original menu')
    return np.diff(cuts(logp[None])[0])


def branch(logp, live, rng):
    """Use an independent RNG. Retain the actual on-policy draw in either stratum."""
    bins = counts(logp)
    require(type(live) is int and 0 <= live < len(bins) and bins[live] > 0, 'Impossible live move')
    favorite = int(logp.argmax())
    remaining = DRAWS-int(bins[favorite])
    if not remaining:
        return None
    if live == favorite:
        bins[favorite] = 0
        other = int(np.searchsorted(np.cumsum(bins), rng.randrange(remaining), side='right'))
        live_mass = DRAWS-remaining
    else:
        other, live_mass = favorite, remaining
    return Fork(live, other, live_mass/DRAWS, (float(logp[live]), float(logp[other])))


def target(sequence, root, rounds=2):
    """Signed forecast or outcome on a complete, verified Runner trajectory."""
    require(type(rounds) is int and rounds > 0 and sequence.result in (-1, 1)
            and len(sequence.rows) == len(sequence.behavior) and 0 <= root < len(sequence.rows),
            'Expected completed trajectory')
    row = sequence.rows[root]
    state = row[4:52]
    require(row[1] > 1 and main_menu(state), 'Expected voluntary Runner opening')
    turn = int(state[2])+rounds
    for i in range(root+1, len(sequence.rows)):
        row = sequence.rows[i]
        if row[1] > 1 and row[6] >= turn and main_menu(row[4:52]):
            return float(sequence.behavior[i][1])
    return float(sequence.result)


def table(rows, *, single_only=False):
    """Build once on CPU before staging. None preserves the old PPO term exactly."""
    require(type(single_only) is bool, 'Unknown supervision mode')
    out = np.zeros((len(rows), 7), dtype=np.float32)
    for i, item in enumerate(rows):
        if item is None:
            continue
        pair, before, live, extra = item
        require((extra is None) == single_only, 'Wrong continuation coverage')
        require(0 < pair.mass < 1 and pair.live != pair.extra
                and all(type(k) is int and 0 <= k < 2**24 for k in (pair.live, pair.extra))
                and -1 <= before <= 1 and -1 <= live <= 1 and (single_only or -1 <= extra <= 1)
                and all(np.isfinite(x) and x <= 1e-5 for x in pair.old), 'Invalid branch evidence')
        if single_only:
            # Keep the same graph layout. Only the mask and live advantage are read.
            out[i, 0], out[i, 5] = pair.mass, live-before
        else:
            out[i] = pair.mass, pair.live, pair.extra, *pair.old, live-before, extra-before
    return torch.from_numpy(out)


def surrogate(logp, ordinary, staged):
    """Replace only selected actor terms. No graph-dependent CPU control flow.

    Weights are probabilities of the favorite and the entire complement.
    Clip ratios using each move's own old log probability before combining.
    The rest of PPO still sees only one live action (including entropy,
    KL, optimizer step, critic, recurrent history and decision count).
    """
    require(staged.shape == (len(logp), 7) and ordinary.shape == (len(logp),)
            and not staged.requires_grad, 'Invalid fixed targets')
    live = staged[:, 0]
    ratio = (logp.gather(1, staged[:, 1:3].long())-staged[:, 3:5]).exp()
    adv = staged[:, 5:7]
    a, b = torch.minimum(ratio*adv, ratio.clamp(.8, 1.2)*adv).unbind(1)
    return torch.where(live > 0, live*a+(1-live)*b, ordinary)
