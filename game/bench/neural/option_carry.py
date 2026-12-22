"""Isolate the contribution of retaining a plan into the next Runner turn.

Observe only voluntary main choices from a single game. The two policies
have identical chance, opponent and other decision laws for a given prefix.
No realized plan, future action or outcome is needed for scoring a menu.
"""
import numpy as np

from option_clock import _boundary, _integer
from option_flow import _mixture, _normalized


def _updated(weights, chosen):
    joint = weights + chosen
    return joint - np.logaddexp.reduce(joint)


class Carry:
    """Compare a two-turn code to an independent redraw on the second turn.

    Both codes come from the distribution at the window opening. Each
    posterior conditions on prior actions made under its own code.
    """
    def __init__(self):
        self.anchor = None
        self.previous = 0
        self.windows = self.crossed = self.next = 0
        self.ratio = self.tv = self.kl = 0.

    def observe(self, turn, boundary, prior, logs, action):
        if not _integer(turn) or not isinstance(boundary, (bool, np.bool_)) or (
                boundary != _boundary(int(turn), self.previous, self.anchor, 2)):
            raise ValueError('Invalid two-turn boundary')
        scores = np.asarray(logs)
        if scores.ndim != 2 or scores.shape[1] < 2 or not _integer(action) or not 0 <= action < scores.shape[1]:
            raise ValueError('Expected a legal voluntary Runner move')
        scores = _normalized(scores, (4, scores.shape[1]))
        if boundary:
            self.opening = _normalized(prior, (4,))
            self.anchor = int(turn)
            self.windows += 1
            self.held = self.opening

        chosen = scores[:, action]
        if turn > self.anchor:
            # At the first second-turn main discard all first-turn action
            # evidence in the redraw arm. Keep subsequent evidence this turn.
            if self.previous == self.anchor:
                self.redraw = self.opening
                self.crossed += 1
            held = _mixture(self.held, scores)
            redraw = _mixture(self.redraw, scores)
            gap = held - redraw
            p = np.exp(held)
            self.next += 1
            self.tv += .5 * float(np.abs(p - np.exp(redraw)).sum())
            self.kl += max(0., float(p @ gap))
            self.ratio += float(gap[action])
            self.redraw = _updated(self.redraw, chosen)

        self.held = _updated(self.held, chosen)
        self.previous = int(turn)

    def report(self):
        """Sum log(held/redraw) on realized moves, TV and forward KL in nats."""
        return dict(ratio=self.ratio, next=self.next, windows=self.windows,
                    crossed=self.crossed, tv=self.tv, kl=self.kl)
