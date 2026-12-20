"""E899. Predict future legal option changes only during verified PPO.

The auxiliary module is deliberately not a child of Policy. A detached
probe has an independent AdamW, gradient norm, RNG-free initialization and
checkpoint. Never pass these labels or predictions to action selection.
"""
from copy import deepcopy

import torch
from torch import nn

from future_menu import KINDS, gather


RATE = 3e-4
WEIGHT = .02


def require(ok, message):
    if not ok:
        raise ValueError(message)


class Forecast(nn.Module):
    def __init__(self, width, mode, device, *, start=0, saved=None):
        super().__init__()
        require(mode in ('probe', 'shared') and type(width) is int and width > 0
                and type(start) is int and start >= 0 and bool(start) == (saved is not None),
                'Wrong forecast assignment or restart')
        self.mode = mode
        self.width = width
        self.next = start
        self.steps = 0
        self.weight = nn.Parameter(torch.zeros(KINDS, width, device=device))
        self.bias = nn.Parameter(torch.zeros(KINDS, device=device))
        self.opt = torch.optim.AdamW(self.parameters(), lr=RATE, foreach=False)
        if saved is not None:
            self.restore(saved)

    def objective(self, features, target, eligible):
        """Compute mean squared distance per eligible menu and unscaled totals."""
        require(features.ndim == 2 and features.size(1) == self.width
                and target.shape == (len(features), KINDS) and eligible.shape == (len(features),)
                and eligible.dtype == torch.bool and not target.requires_grad,
                'Invalid future menu labels')
        self.opt.zero_grad(set_to_none=True)
        # The input is the readout of the sampled, legal action. Detach only
        # the control, so the head receives identical gradients at equal weights.
        x = features.detach() if self.mode == 'probe' else features
        prediction = nn.functional.linear(x.float(), self.weight, self.bias)
        squared = (prediction-target).square().sum(1)
        total = (squared*eligible).sum()
        count = eligible.sum()
        zero = (target.square().sum(1)*eligible).sum()
        return WEIGHT*total/count.clamp_min(1), torch.stack((count, total.detach(), zero))

    def loss(self, features, batch):
        return self.objective(features, *gather(batch))

    def step(self):
        require(all(p.grad is not None for p in self.parameters()), 'Missing forecast gradient')
        norm = nn.utils.clip_grad_norm_(self.parameters(), 1., error_if_nonfinite=False)
        self.opt.step()
        self.steps += 1
        # Join the existing delayed finite check without changing its group
        # sizes. This norm must never affect the model's clipping coefficient.
        return norm

    def _validate(self):
        params = tuple(self.parameters())
        state = self.opt.state
        require(len(state) == len(params) and self.steps > 0, 'Incomplete forecast optimizer')
        for p in params:
            slot = state[p]
            require(set(slot) == {'step', 'exp_avg', 'exp_avg_sq'} and slot['step'].numel() == 1
                    and slot['step'].item() == self.steps
                    and all(t.shape == p.shape and t.dtype == p.dtype and torch.isfinite(t).all().item()
                            for t in (p, slot['exp_avg'], slot['exp_avg_sq']))
                    and (slot['exp_avg_sq'] >= 0).all().item(), 'Invalid forecast moments')

    def snapshot(self, iteration):
        require(iteration == self.next, 'Skipped forecast iteration')
        self._validate()
        self.next += 1
        return dict(mode=self.mode, width=self.width, weight=WEIGHT, rate=RATE, next=self.next,
                    steps=self.steps, model=deepcopy(self.state_dict()), opt=deepcopy(self.opt.state_dict()))

    def restore(self, saved):
        require(saved.keys() == {'mode', 'width', 'weight', 'rate', 'next', 'steps', 'model', 'opt'}
                and saved['mode'] == self.mode and saved['width'] == self.width
                and saved['weight'] == WEIGHT and saved['rate'] == RATE and saved['next'] == self.next
                and type(saved['steps']) is int and saved['steps'] >= 2*self.next
                and saved['opt']['param_groups'] == self.opt.state_dict()['param_groups'],
                'Wrong forecast checkpoint')
        self.steps = saved['steps']
        self.load_state_dict(saved['model'], strict=True)
        self.opt.load_state_dict(deepcopy(saved['opt']))
        self._validate()
