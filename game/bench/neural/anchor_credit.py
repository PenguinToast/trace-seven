"""E800. Two-seat policy regularization against a fixed Scratch parent.

Penalize departure from the starting policy on the *same* seat history.
The other player receives the opposite amount. Use the full distribution
for state costs. Only the local actor derivative needs the actual choice.
"""
import numpy as np


def charges(logp, prior, answers):
    """One ragged menu per row, padded at the right with negative infinity."""
    if (logp.shape != prior.shape or logp.ndim != 2 or answers.shape != (len(logp),)
            or answers.dtype.kind not in 'iu'):
        raise ValueError('Expected matched legal menus')
    mask = np.isfinite(logp)
    if (not np.array_equal(mask, np.isfinite(prior)) or (logp > 0).any() or (prior > 0).any()
            or np.any(mask[:, 1:] & ~mask[:, :-1]) or np.any(answers < 0) or np.any(answers >= mask.sum(1))
            or not np.allclose(np.exp(logp).sum(1), 1., rtol=2.e-6)
            or not np.allclose(np.exp(prior).sum(1), 1., rtol=2.e-6)):
        raise ValueError('Menu, legal action or distribution mismatch')
    # Use the nonnegative KL summand p log(p/q) + q - p.
    p = np.exp(logp.astype(float))
    diff = np.subtract(logp, prior, out=np.zeros_like(p), where=mask, dtype=float)
    cost = (p*diff + np.exp(prior.astype(float)) - p).sum(1).clip(min=0.)
    return cost, diff[np.arange(len(logp)), answers]


def shifts(sides, active, divergence, sampled, actor=.8, critic=.95):
    """Return additive changes per unit coefficient, in chronological order.

    An intervening opponent state contributes its KL with positive sign
    to this seat. Only this seat's voluntary decisions advance its GAE
    clock. A forced row still has a critic target. The actor gets the
    sampled derivative minus its expectation at its own decision.
    """
    n = len(sides)
    if (not n or not all(x.shape == (n,) for x in (sides, active, divergence, sampled))
            or active.dtype != bool or not np.isin(sides, [0, 1]).all()
            or not (np.isfinite(divergence).all() and np.isfinite(sampled).all())
            or np.any(divergence < 0) or np.any(divergence[~active]) or np.any(sampled[~active])
            or not 0 <= actor <= 1 or not 0 <= critic <= 1):
        raise ValueError('Incomplete or invalid regularized game')
    # Zero-sum immediate cost from Corp's perspective.
    reward = np.where(sides == 0, -divergence, divergence)
    prefix = np.append(0., reward.cumsum())
    change = np.zeros(n)
    target = np.empty(n)
    for role in (0, 1):
        positions = np.flatnonzero(sides == role)
        if not len(positions):
            raise ValueError('Missing seat')
        intervals = np.diff(prefix[np.append(positions, n)]) * (1.-2.*role)
        a = v = 0.
        for i, r in zip(positions[::-1], intervals[::-1], strict=True):
            a += r
            v += r
            target[i] = v
            if active[i]:
                change[i] = a + divergence[i] - sampled[i]
                a *= actor
                v *= critic
    return change, target
