"""E1308. Which parts of Hold change the next move on its own histories?

Compare observable actions with the private option marginalized out.
Previous Runner main choices update each model's posterior separately.
Every other decision, observation and chance factor cancels given this
history and the common frozen backbone. Keep the conditioning histories
from Hold even when a comparison policy would usually visit other states.

Sum conditional KL in bits for the chain rule estimate. TV distances
describe individual decisions only. These contrasts are not additive.
"""
from math import fsum, log

import torch

from checkpoint_window import require
from option_batch import FIXED, pack
from option_play import batch
from option_policy import PLANS
from plan_dependence import _history, _starts


STAGES = ('first', 'later', 'next')
RIVALS = ('parent', 'fixed', 'redraw')


def _trajectory(game, head, fixed):
    b = batch(game)
    first, turn = b['boundary'], b['turn']
    anchor = _starts(first)
    require(first[0] and turn[0] >= 1 and (turn.diff() >= 0).all()
            and torch.equal(first[1:], turn[1:] >= turn[anchor[:-1]] + 2)
            and torch.equal(b['plan'], b['plan'][anchor]) and torch.equal(b['plan'], b['option']),
            'Expected two-turn Hold records')
    second = turn > turn[anchor]
    redraw = _starts(first | (second & ~second.roll(1)))

    features = {k: b[k] for k in ('context', 'moves', 'logits', 'base_value')}
    data = pack(head, **features)
    scores = data[:, FIXED:].reshape(len(game), -1, PLANS).transpose(1, 2).log_softmax(2)
    manager = data[:, 1:1+PLANS].log_softmax(1)
    # Verify the actual behavior scores before marginalizing the latent.
    posterior = _history(b, scores, manager, torch.zeros_like(first))
    legal = b['logits'].isfinite()
    require(torch.equal(scores.isfinite(), legal[:, None].expand_as(scores))
            and legal.sum(1).min() >= 2, 'Invalid legal action set')

    # The sampler renormalizes exp(float logp) in double precision. Keep
    # comparison probabilities in log space for rare legal alternatives.
    p = scores.double().log_softmax(2)
    chosen = p[torch.arange(len(game)), :, b['action']]
    before = torch.nn.functional.pad(chosen[:-1].cumsum(0), (0, 0, 1, 0))

    def mixture(log_weights):
        return torch.logsumexp(log_weights[:, :, None] + p, 1)

    def predict(prior, start):
        # Both priors come from the window's opening. Only the start of
        # the evidence differs. The current choice never enters its forecast.
        logits = prior[anchor].double() + (before-before[start])
        return mixture(logits.log_softmax(1))

    hold = mixture(posterior.log())
    parent = b['logits'].log_softmax(1).double().log_softmax(1)
    marginal = predict(fixed.manager(b['context']).log_softmax(1), anchor)
    fresh = torch.where(second[:, None], predict(manager, redraw), hold)
    other = torch.stack((parent, marginal, fresh), 1)
    prob = hold.exp()[:, None]
    tv = (prob-other.exp()).abs().sum(2)/2
    ratio = (hold[:, None]-other).masked_fill(~legal[:, None], 0.)
    kl = ((prob*ratio).sum(2)/log(2)).clamp_min(0.)
    require(torch.isfinite(tv).all() and torch.isfinite(kl).all(), 'Invalid action contrast')
    return (first, ~first & ~second, second), torch.stack((tv, kl), 2)


def _summary(totals):
    windows = totals['first'][0]
    require(windows > 0, 'No plan windows')
    totals['all'] = (sum(n for n, _ in totals.values()), sum(t for _, t in totals.values()))
    result = {}
    for stage, (count, values) in totals.items():
        row = result[stage] = dict(count=count)
        for label, (tv, bits) in zip(RIVALS, values.tolist(), strict=True):
            row[label] = dict(tv=tv/count if count else None, kl_bits=bits/count if count else None,
                              sum_tv=tv, sum_kl_bits=bits, kl_bits_per_window=bits/windows)
    return result


@torch.no_grad()
def attribution(actor, fixed):
    """Score a credited option_field Hold actor and its fixed comparison head.

    Each stage reports means per observed opportunity, sums and KL per
    *started* window, including windows with no second-turn opportunity.
    No realized result, sampled code or next action selects a distribution.
    """
    require(actor.mode == actor.duration == 2, 'Expected Hold actor')
    require(not fixed.preference.count_nonzero() and fixed.bias.isfinite().all()
            and torch.equal(actor.head.action, fixed.action), 'Expected fixed manager and same executor')
    totals = {s: (0, torch.zeros((len(RIVALS), 2), dtype=torch.float64)) for s in STAGES}
    for game in actor.records:
        if game:
            masks, scores = _trajectory(game, actor.head, fixed)
            for stage, mask in zip(STAGES, masks, strict=True):
                n, total = totals[stage]
                totals[stage] = n+int(mask.sum()), total+scores[mask].sum(0)
    return _summary(totals)


def combine(reports):
    """Pool blocks by opportunity and window counts, including a short final block."""
    blocks = list(reports)
    totals = {}
    for stage in STAGES:
        rows = [r[stage] for r in blocks]
        values = [[fsum(row[label][k] for row in rows) for k in ('sum_tv', 'sum_kl_bits')]
                  for label in RIVALS]
        totals[stage] = sum(row['count'] for row in rows), torch.tensor(values, dtype=torch.float64)
    return _summary(totals)
