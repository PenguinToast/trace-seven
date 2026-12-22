"""E1302. Compute every executor in one forward pass before choosing a plan.

The matrix travels beside ordinary logits. Its second dimension contains
one base value, four manager scores, one manager value, four option values,
then four scores per move. The rollout graph may pad both rows and actions.
Keep move-major ordering so removing trailing action slots is a crop.
"""
import torch
from torch.nn import functional as F
from option_policy import PLANS, _shift


FIXED = 2 + 2*PLANS


def pack(head, context, moves, logits, base_value):
    # Called with the last policy linear layer's *input*, not the raw
    # readout or the feature of a recorded choice. No hidden labels.
    correction = F.linear(moves, head.action)
    scores = logits.unsqueeze(-1) + (correction[..., :1] + correction[..., 1:])
    value = F.linear(context, head.value, head.offset)
    executor = _shift(base_value[:, None], value[:, :1]+value[:, 1:-1])
    manager = _shift(base_value, value[:, -1])
    return torch.cat((base_value[:, None], head.manager(context), manager[:, None],
                      executor, scores.flatten(1)), dim=1)


def crop(data, n, width):
    if (data.ndim != 2 or not 0 < n <= len(data) or width < 1
            or data.size(1) < FIXED+PLANS*width or (data.size(1)-FIXED) % PLANS):
        raise ValueError('Invalid option buffer')
    return data[:n, :FIXED+PLANS*width]


def select(data, option):
    """Apply host plan choices from the same history after a single transfer."""
    n = len(data)
    if option.shape != (n,) or option.dtype != torch.long:
        raise ValueError('Missing plan indices')
    plan = data[:, 1:1+PLANS]
    before = data[:, 1+PLANS]
    value = data[:, 2+PLANS:FIXED].gather(1, option[:, None]).squeeze(1)
    scores = data[:, FIXED:].reshape(n, -1, PLANS)
    z = scores.gather(2, option[:, None, None].expand(-1, scores.size(1), 1)).squeeze(2)
    return z, value, plan, before
