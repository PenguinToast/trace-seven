"""E1313. Exact plan marginalization on recorded E1307 Runner main actions.

The log likelihoods omit the common frozen policy at non-main choices,
opponent, chance and deal factors. Use their differences within the
same game. They never condition on private option draws. Check those
draws separately against the behavior path before marginalizing.
"""
import torch

from checkpoint_window import require
from option_batch import FIXED, pack
from option_execution import Execution, RESET
from option_field import Redraw
from option_play import batch
from option_policy import PLANS
from plan_dependence import _starts


def _game(game, head, fixed, source, redraw):
    if not game:
        return dict(hold=0., redraw=0., fixed=0.)
    b = batch(game)
    index = torch.arange(len(game))
    first, turn = b['boundary'], b['turn']
    anchor = _starts(first)
    require(first[0] and turn[0] >= 1 and (turn.diff() >= 0).all()
            and torch.equal(first[1:], turn[1:] >= turn[anchor[:-1]] + 2),
            'Wrong plan window')
    second = turn > turn[anchor]
    plan, option, move = b['plan'], b['option'], b['action']
    require((plan >= 0).all() and (plan < PLANS).all() and torch.equal(plan, plan[anchor])
            and (option >= 0).all() and (option < PLANS).all()
            and torch.equal(option[~second], plan[~second])
            and (torch.equal(option, option[_starts(first | (second & ~second.roll(1)))])
                 if redraw else torch.equal(option, plan)), 'Wrong executor continuation')

    data = pack(head, **{k: b[k] for k in ('context', 'moves', 'logits', 'base_value')})
    manager = data[:, 1:1+PLANS].log_softmax(1)
    marginal = fixed.manager(b['context']).log_softmax(1)
    behavior = marginal if source is fixed else manager
    scores = data[:, FIXED:].reshape(len(game), -1, PLANS).transpose(1, 2).log_softmax(2)
    require((move >= 0).all() and (move < scores.size(2)).all()
            and (scores[index, option, move]-b['old_logp']).abs().max() < .0001
            and (behavior[index, plan]*first-b['old_manager_logp']).abs().max() < .0001,
            'Recorded action or plan probability mismatch')

    # The behavior sampler exponentiates FP32 log scores in double
    # precision, then uses a uniform scaled by the sum of those weights.
    prior = manager[first].double().log_softmax(1)
    fixed_prior = marginal[first].double().log_softmax(1)
    chosen = scores.double().log_softmax(2)[index, :, move]
    require(chosen.isfinite().all() and prior.isfinite().all() and fixed_prior.isfinite().all(),
            'Invalid alternative probability')
    # Separate slots for turns one and two of every window. A missing
    # second turn has log likelihood zero under every possible code.
    slot = 2*(first.long().cumsum(0)-1) + second.long()
    total = chosen.new_zeros((2*len(prior), PLANS)).index_add_(0, slot, chosen)
    opening, later = total[::2], total[1::2]
    # A single draw accounts for every action under Hold and Fixed.
    # Redraw has a second independent draw from the same opening prior.
    def integrate(weights, evidence):
        return float((weights+evidence).logsumexp(1).sum())
    return dict(hold=integrate(prior, opening+later),
                redraw=integrate(prior, opening)+integrate(prior, later),
                fixed=integrate(fixed_prior, opening+later))


@torch.no_grad()
def likelihoods(actor, models):
    """Natural logs in game order for a frozen Hold, Redraw or Fixed actor."""
    head, fixed = models['hold'], models['fixed']
    require(head is models['redraw'] and fixed is not head and torch.equal(head.action, fixed.action)
            and not fixed.preference.count_nonzero() and fixed.bias.isfinite().all(),
            'Wrong E1307 comparison heads')
    redraw = actor.mode == RESET
    require(actor.duration == 2 and len(actor.records) == len(actor.clocks)
            and (actor.head is head if redraw else actor.mode == 2 and (actor.head is head or actor.head is fixed))
            and all(c.clock.duration == 2 and (isinstance(c, Redraw) if redraw else
                    isinstance(c, Execution) and not c.reset) for c in actor.clocks),
            'Wrong E1307 behavior source')
    return [_game(game, head, fixed, actor.head, redraw) for game in actor.records]
