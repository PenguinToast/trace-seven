"""Online diagnostics of a frozen two-turn Runner policy on its own histories.

Use one Flow per game. Observe voluntary main decisions only after sampling
the move. No plan draw or future action enters the current marginal.
"""
import numpy as np

from option_clock import _boundary, _integer


PHASES = ('opening', 'later', 'next')
COMPARISONS = ('erased', 'collapsed', 'plain')


def _normalized(x, shape):
    row = np.asarray(x)
    if row.shape != shape or row.dtype.kind != 'f' or not np.isfinite(row).all():
        raise ValueError('Invalid legal log probabilities')
    logs = row.astype(np.float64, copy=False)
    mass = np.logaddexp.reduce(logs, axis=-1, keepdims=True)
    if (np.abs(mass) > 1e-5).any():
        raise ValueError('Expected normalized log probabilities')
    return logs - mass


def _mixture(weights, logp):
    return np.logaddexp.reduce(weights[:, None] + logp, axis=0)


class Flow:
    """Compare the next-action distribution with three frozen alternatives.

    Erased independently draws a code on every click from the original
    opening prior. Collapsed uses the mean executor logits. Plain has its
    own trained linear correction. The caller supplies their legal log
    probabilities at the actual sampling temperature.
    """
    def __init__(self):
        self.anchor = None
        self.previous = 0
        self.sums = {phase: dict(count=0, **{name + suffix: 0.0 for name in COMPARISONS
                                            for suffix in ('_tv', '_kl')}) for phase in PHASES}

    def observe(self, turn, boundary, prior, logp, collapsed, plain, action):
        if not _integer(turn) or not isinstance(boundary, (bool, np.bool_)) or (
                boundary != _boundary(int(turn), self.previous, self.anchor, 2)):
            raise ValueError('Invalid two-turn boundary')
        scores = np.asarray(logp)
        if scores.ndim != 2 or scores.shape[1] < 2 or not _integer(action) or not 0 <= action < scores.shape[1]:
            raise ValueError('Expected a legal voluntary Runner move')
        n = scores.shape[1]
        scores = _normalized(scores, (4, n))
        collapsed = _normalized(collapsed, (n,))
        plain = _normalized(plain, (n,))
        opening = _normalized(prior, (4,)) if boundary else self.opening
        before = opening if boundary else self.posterior
        current = _mixture(before, scores)
        erased = current if boundary else _mixture(opening, scores)
        p = np.exp(current)
        phase = 'opening' if boundary else 'later' if turn == self.anchor else 'next'
        row = self.sums[phase]
        row['count'] += 1
        for name, other in zip(COMPARISONS, (erased, collapsed, plain), strict=True):
            row[name + '_tv'] += float(np.abs(p - np.exp(other)).sum()) * .5
            # Roundoff can give a tiny negative divergence for equal policies.
            row[name + '_kl'] += max(0.0, float(p @ (current - other)))

        # The chosen action informs only subsequent decisions in this window.
        updated = before + scores[:, action]
        self.posterior = updated - np.logaddexp.reduce(updated)
        self.opening = opening
        if boundary:
            self.anchor = int(turn)
        self.previous = int(turn)

    def report(self):
        """Return sums over decisions. KL is marginal-to-alternative in nats."""
        return {phase: dict(row) for phase, row in self.sums.items()}
