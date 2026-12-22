"""E1300. Hierarchical PPO on voluntary Runner main choices.

Both levels use the original policy's seat-visible context. The manager chooses
before the first action of a plan. Execution uses the recorded option throughout
that plan, including when a shuffled training block starts partway through it.
"""
import torch
from torch import nn
from torch.nn import functional as F


PLANS = 4


def _shift(base, delta):
    # tanh(atanh(base) + delta), without inverting a rounded +/-1 forecast
    # or changing any parent value when the correction is zero.
    shift = delta.tanh().clamp(-.999999, .999999)
    return (base + shift) / (1 + base * shift)


class Options(nn.Module):
    """Zero residuals preserve the parent exactly and consume no sampling RNG."""

    def __init__(self, width=192):
        super().__init__()
        self.preference = nn.Parameter(torch.zeros(PLANS, width))
        self.bias = nn.Parameter(torch.zeros(PLANS))
        # Row zero adapts the ordinary executor. The following rows let
        # plans specialize even on menus with the same available actions.
        self.action = nn.Parameter(torch.zeros(1 + PLANS, width))
        # The last value row is the manager's separate pre-option baseline.
        self.value = nn.Parameter(torch.zeros(2 + PLANS, width))
        self.offset = nn.Parameter(torch.zeros(2 + PLANS))

    def manager(self, context):
        return F.linear(context, self.preference, self.bias)

    def forward(self, context, moves, logits, base_value, option):
        slot = option[:, None] + 1
        scores = F.linear(moves, self.action)
        selected = scores.gather(2, slot[:, None].expand(-1, moves.size(1), -1)).squeeze(2)
        conditional = logits + (scores[:, :, 0] + selected)
        values = F.linear(context, self.value, self.offset)
        correction = values[:, 0] + values.gather(1, slot).squeeze(1)
        return (conditional, _shift(base_value, correction),
                self.manager(context), _shift(base_value, values[:, -1]))


def _level(logits, value, action, old_logp, advantage, returns, active):
    # A block can have no plan boundaries. Keep the same operations and
    # gradient buffers in that case, with zero contribution from this level.
    count = active.sum()
    denom = count.clamp_min(1)

    def mean(x):
        return (x * active).sum() / denom

    logp = logits.log_softmax(1)
    chosen = logp.gather(1, action[:, None]).squeeze(1)
    change = chosen - old_logp
    ratio = change.exp()
    policy = -mean(torch.minimum(ratio * advantage, ratio.clamp(.8, 1.2) * advantage))
    critic = mean((value - returns).square())
    # Padded moves have exactly zero mass. Avoid 0 * -inf in both directions.
    entropy = -mean((logp.exp() * logp.masked_fill(logp.isneginf(), 0.)).sum(1))
    with torch.no_grad():
        stats = dict(count=count, policy=policy.detach(), value=critic.detach(), entropy=entropy.detach(),
                     kl=mean(torch.expm1(change) - change), clip_fraction=mean((ratio - 1.).abs() > .2))
    return policy + .25 * critic - .003 * entropy, stats


def objective(net, batch):
    """Use conditional move likelihoods on each row and plan likelihoods once per boundary."""
    option = batch['option']
    logits, value, manager, baseline = net(batch['context'], batch['moves'], batch['logits'],
                                           batch['base_value'], option)
    loss, stats = _level(logits, value, batch['action'], batch['old_logp'], batch['advantage'],
                         batch['returns'], torch.ones_like(value))
    extra, plan = _level(manager, baseline, option, batch['old_manager_logp'],
                         batch['manager_advantage'], batch['manager_returns'], batch['boundary'].float())
    stats.update(('manager_' + key, item) for key, item in plan.items())
    return loss + extra, stats
