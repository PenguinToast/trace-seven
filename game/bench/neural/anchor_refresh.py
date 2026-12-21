"""E1004. A sparse KL backward reused across fresh PPO minibatches.

Only for isolated research. Call before the normal clip, once for each
real delivery from Plan.update. Never call from the CUDA graph or its
warmups. The PPO graph owns .grad buffers and AdamW stays with the caller.
"""
from dataclasses import dataclass
from math import isfinite

import torch

import anchor_memory


@dataclass(frozen=True)
class Penalty:
    params: tuple
    gradients: tuple
    cost: float

    @classmethod
    def measure(cls, net, chunks):
        params = tuple(p for p in net.parameters() if p.requires_grad)
        with torch.enable_grad():
            loss = anchor_memory.loss(net, chunks)
            grad = torch.autograd.grad(loss, params, allow_unused=True)
        # Exclude disconnected heads entirely. Creating zero gradients for
        # them would start AdamW clocks and apply weight decay.
        used = [(p, g.detach()) for p, g in zip(params, grad, strict=True) if g is not None]
        if not used or not torch.isfinite(loss):
            raise ValueError('No finite historical loss')
        weights, values = zip(*used, strict=True)
        if not torch.isfinite(torch.stack([v.norm() for v in values])).all():
            raise ValueError('Nonfinite historical gradient')
        return cls(weights, values, loss.item())

    @torch.no_grad()
    def add(self, coefficient):
        if not isfinite(coefficient) or coefficient < 0:
            raise ValueError('Invalid historical coefficient')
        buffers = [p.grad for p in self.params]
        if any(g is None for g in buffers):
            raise ValueError('Expected a delivered fresh backward')
        if coefficient:
            torch._foreach_add_(buffers, list(self.gradients), alpha=coefficient)


def partitions(pool, steps):
    """Use all distinct chunks before repeating any. Limit lag to 16 steps."""
    count = max(min(steps, 2), (steps+15)//16)
    if not pool:
        return {}
    if len(pool) < count:
        # Exceptionally long games can require over 16 refreshes while
        # only one generation is available. Cycle in the fixed draw order.
        return {i*steps//count: pool[i % len(pool):i % len(pool)+1] for i in range(count)}
    return {i*steps//count: pool[i*len(pool)//count:(i+1)*len(pool)//count][:64]
            for i in range(count)}


class Replay:
    """One pass. Warm up linearly until eight generations have been collected."""

    def __init__(self, memory, update, pass_index, steps, coefficient):
        if (type(steps) is not int or steps <= 0 or type(coefficient) not in (int, float)
                or not 0 <= coefficient <= .3):
            raise ValueError('Invalid historical pass')
        pool = memory.draw(update, 128, pass_index=pass_index)
        self.refresh = partitions(pool, steps)
        self.scale = min(1., len(memory.history)/anchor_memory.AGES)
        self.coefficient = coefficient
        self.steps = steps
        self.count = 0
        self.penalty = None
        self.net = None
        self.costs = []

    def apply(self, net):
        if self.count >= self.steps or (self.net is not None and net is not self.net):
            raise ValueError('Wrong historical learner or excess step')
        self.net = net
        if self.count in self.refresh:
            self.penalty = Penalty.measure(net, self.refresh[self.count])
            self.costs.append(self.penalty.cost)
        if self.penalty is not None:
            self.penalty.add(self.coefficient * self.scale)
        self.count += 1

    def finish(self):
        if self.count != self.steps or len(self.costs) != len(self.refresh):
            raise ValueError('Incomplete historical pass')
        return dict(steps=self.steps, coefficient=self.coefficient, scale=self.scale, costs=list(self.costs),
                    blocks=sum(map(len, self.refresh.values())))
