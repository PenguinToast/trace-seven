"""E1349. Learn from later Runner openings without another simulation.

Call apply() on the accepted batch after ordinary credit and before
building the learner's target table. Keep the behavior and critic intact.
No forecast after the root is used for inference or to select a root.
"""
import numpy as np

from checkpoint_window import require
from plan_features import main_menu


def choose(turn, main, rounds, scope):
    """Map each chosen voluntary decision to a later opening or the terminal sentinel."""
    require(type(rounds) is int and rounds in (1, 2) and scope in ('opening', 'main') and
            turn.ndim == 1 and turn.dtype.kind in 'iu' and main.shape == turn.shape and
            main.dtype == np.bool_ and (turn >= 0).all() and (turn[1:] >= turn[:-1]).all(),
            'Invalid horizon, selection or round order')
    indices = np.flatnonzero(main)
    turns = turn[indices].astype(np.int64)
    first = indices[np.flatnonzero(np.diff(turns, prepend=-1))]
    roots = first if scope == 'opening' else indices
    offsets = np.searchsorted(turns, turn[roots].astype(np.int64)+rounds)
    return roots, np.append(indices, len(turn))[offsets]


def prepare(seq, rounds, scope):
    """Prepare detached actor-label changes, with no mutation of the input."""
    n = len(seq.rows)
    require(n > 0 and seq.behavior is not None and len(seq.behavior) == n and seq.result in (-1, 1)
            and seq.advantages.shape == seq.returns.shape == (n,) and seq.advantages.dtype == np.float32
            and seq.advantages.flags.writeable and not np.shares_memory(seq.advantages, seq.returns)
            and np.isfinite(seq.advantages).all(), 'Expected original credited histories')
    heads = np.stack([row[:52] for row in seq.rows])
    side = heads[0, 4]
    require(side in (0, 1) and (heads[:, 4] == side).all() and (heads[:, 1] > 0).all(),
            'Mixed seat or incomplete decisions')
    main = (heads[:, 1] > 1) & main_menu(heads[:, 4:])
    roots, future = choose(heads[:, 6], main, rounds, scope)
    require(side == 1 or len(roots) == 0, 'Unexpected Corp target')
    values = np.array([row[1] for row in seq.behavior]+[seq.result], dtype=np.float64)
    require((np.abs(values) <= 1).all(), 'Invalid forecast')
    return roots, (values[future]-values[roots]).astype(np.float32)


def apply(sequences, rounds, scope, share=1.):
    """Validate the entire rollout before writing any chosen Runner advantages."""
    require(type(share) in (float, int) and 0 <= share <= 1 and sequences and
            len({id(s.advantages) for s in sequences}) == len(sequences), 'Invalid actor assignment')
    updates = [prepare(s, rounds, scope) for s in sequences]
    for s, (roots, target) in zip(sequences, updates, strict=True):
        if len(roots) and share:
            old = s.advantages[roots]
            s.advantages[roots] = target if share == 1 else (1-share)*old+share*target
    return sum(len(roots) for roots, _ in updates)
