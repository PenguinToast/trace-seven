"""Inference and fitted policy ratios for E1232.

Only voluntary Runner main menus enter the plan history. Integrate out
one independent fair sign per window rather than observing or guessing
the sign. All leanings are centered on the legal clean distribution.
"""
import math

import torch


def window(turn, duration=2):
    if duration not in (1,2) or turn < 1:
        raise ValueError('Invalid Runner turn')
    return (turn-1)//duration


def features(z, p):
    """z [actions, width], p [actions]. Condition on this menu only."""
    delta = z-p@z
    return delta*torch.rsqrt(delta.square().mean(-1,keepdim=True)+.001)


def tilt(x, p, w):
    y = .45*torch.tanh(x@w)
    return y-p@y


class Plan:
    """Per-game memory. Observe the selected move only after sampling."""
    def __init__(self, duration):
        self.duration = duration
        self.turn = self.bucket = 0
        self.odds = 0.
        self.pending = None

    def propose(self, turn, p, d):
        if self.pending is not None or turn < self.turn:
            raise ValueError('Out of order plan decision')
        k = window(turn,self.duration)
        if k != self.bucket:
            self.odds = 0.
        self.turn,self.bucket = turn,k
        if (p.ndim != 1 or p.shape != d.shape or len(p)<2 or not (p>=0).all()
                or not (d.abs()<=.901).all() or not abs(float(p.sum())-1)<1e-5
                or not abs(float(p@d))<1e-5):
            raise ValueError('Invalid menu or uncentered preference')
        self.pending = d
        return p*(1+math.tanh(self.odds)*d)

    def commit(self, move):
        if self.pending is None or not 0 <= move < len(self.pending):
            raise ValueError('Missing menu or illegal action')
        self.odds += math.atanh(float(self.pending[move]))
        self.pending = None


def conditional(d, chosen, group, steps):
    """Return per-action likelihood ratios, prior to the draw at each row.

    The group/step grid has one row per game-window and one column
    per chronological main decision. A strictly lagged sum of log odds
    prevents any future or current label from affecting its own policy.
    """
    x = d[torch.arange(len(d)), chosen].atanh()
    path = x.new_zeros(int(group[-1])+1, int(steps.max())+1)
    path[group,steps] = x
    past = torch.nn.functional.pad(path.cumsum(1)[:,:-1],(1,0))
    return 1+past[group,steps,None].tanh()*d
