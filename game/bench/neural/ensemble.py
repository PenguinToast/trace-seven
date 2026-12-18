"""Evaluate two frozen policies on the same observation and actual move history."""
import math

import torch
from torch import nn

from model import state_width


class Ensemble(nn.Module):
    def __init__(self, left, right, method, temperature):
        super().__init__()
        if left.spec != right.spec or left.device != right.device:
            raise ValueError('Ensemble members must see the same inputs on the same device')
        if method not in ('logits', 'probabilities') or not math.isfinite(temperature) or temperature <= 0:
            raise ValueError('Invalid ensemble settings')
        self.left, self.right = left, right
        self.method, self.temperature = method, temperature
        self.width = left.width + right.width
        self.state_width = state_width(left) + state_width(right)
        self.device, self.spec = left.device, left.spec
        # Aggregate only voluntary decisions. Columns cover both seats
        # separately, split by whether the acting seat has a main action.
        self.register_buffer('counts', torch.zeros(4, 3, dtype=torch.float64, device=self.device))
        self.eval()

    def forward(self, state, board, actions, hidden):
        if self.training or torch.is_grad_enabled():
            raise ValueError('Frozen ensembles are for evaluation only')
        # Each model owns its own recurrent state, including on forced
        # decisions. The arena stores the concatenation by game and seat.
        x, y = hidden.split([state_width(self.left), state_width(self.right)], dim=-1)
        a, va, _, ha = self.left(state, board, actions, x.contiguous(), compute_belief=False)
        b, vb, _, hb = self.right(state, board, actions, y.contiguous(), compute_belief=False)
        la = (a / self.temperature).log_softmax(-1)
        lb = (b / self.temperature).log_softmax(-1)
        if self.method == 'logits':
            scores = (a + b) * .5
        else:
            # The arena will divide once by temperature before sampling.
            # Return a score whose softmax there is exactly the arithmetic
            # mean of the two individual *tempered* distributions.
            scores = (torch.logaddexp(la, lb) - math.log(2)) * self.temperature
        seat = state[:, 0].long()
        main = (state[:, 3] == 2) & (state[:, 1] == seat)
        voluntary = (actions[:, :, 1] != 0).sum(1) > 1
        diff = a.argmax(1) != b.argmax(1)
        tv = (la.exp() - lb.exp()).abs().sum(1) * .5
        bins = seat * 2 + main.long()
        # A tiny dense reduction avoids atomics and a device sync per row.
        mask = (torch.arange(4, device=self.device)[:, None] == bins) & voluntary
        self.counts += mask.double() @ torch.stack((torch.ones_like(tv), diff, tv), 1).double()
        return scores, (va + vb) * .5, None, torch.cat((ha, hb), -1)

    def disagreement(self):
        return {name: dict(choices=int(n), different_top=int(d), mean_tv=tv / n if n else None)
                for name, (n, d, tv) in zip(('corp_other', 'corp_main', 'runner_other', 'runner_main'),
                                           self.counts.tolist(), strict=True)}
