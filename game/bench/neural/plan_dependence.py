"""E1305. Intervene on the plan while holding each observed choice fixed.

Call dependence(actor) on credited Seats or Packed games before updating
the head. Use on_menus(actor, alternative_head) for a paired comparison of
executor specialization on the very same histories. All probabilities
refer to the next sampled action. No simulated outcomes enter these metrics.
"""
from math import log

import torch

from checkpoint_window import require
from option_batch import FIXED, pack
from option_execution import RESET
from option_play import batch
from option_policy import PLANS


def _information(p, weights):
    # H(mixture) - E[H(action | code)]. Zero-mass padding contributes nothing.
    mixture = (p * weights[:, :, None]).sum(1)
    conditional = (torch.special.entr(p).sum(2) * weights).sum(1)
    return (torch.special.entr(mixture).sum(1) - conditional).clamp_min(0.) / log(2)


def _interventions(p):
    """Switch between each distinct pair of codes independently of the manager."""
    i, j = torch.triu_indices(PLANS, PLANS, 1)
    distance = (p[:, i]-p[:, j]).abs().sum(2)/2
    # A single uniform is mapped through each CDF, as in option_play.sample.
    # Integrate intervals choosing the same action. Unlike TV this depends
    # on the order of legal actions. Neither calculation consumes a draw.
    end = p.cumsum(2)
    start = torch.nn.functional.pad(end[:, :, :-1], (1, 0))
    overlap = torch.minimum(end[:, i], end[:, j]) - torch.maximum(start[:, i], start[:, j])
    change = (1 - overlap.clamp_min(0.).sum(2)).clamp_min(0.)
    uniform = torch.full_like(p[:, :, 0], 1/PLANS)
    return dict(pair_tv=distance.mean(1), draw_change=change.mean(1), bits=_information(p, uniform))


def _starts(boundaries):
    return (torch.arange(len(boundaries)) * boundaries).cummax(0).values


def _history(b, scores, manager, second_reset):
    """Infer the code from earlier own moves only, before the current choice.

    The frozen backbone, other player, chance and timing decisions have the
    same likelihood for every code conditional on this history. Only Runner
    main actions supply evidence. A reset draws once on the second turn.
    """
    index = torch.arange(len(scores))
    chosen = scores[index, :, b['action']]
    require((chosen[index, b['option']]-b['old_logp']).abs().max() < .0001
            and ((manager[index, b['plan']]-b['old_manager_logp'])*b['boundary']).abs().max() < .0001,
            'Behavior changed before plan diagnosis')
    start = _starts(b['boundary'] | (second_reset & ~second_reset.roll(1)))
    prior = manager.double().masked_fill(second_reset[:, None], 0.)[start]
    # Match sampling, which normalizes exp(logp) in double precision.
    logp = scores.double().log_softmax(2)[index, :, b['action']]
    before = torch.nn.functional.pad(logp[:-1].cumsum(0), (0, 0, 1, 0))
    return (prior + (before-before[start])).softmax(1)


@torch.no_grad()
def _measure(actor, head, behavior):
    rows = []
    for game in actor.records:
        if not game:
            continue
        b = batch(game)
        first, turn = b['boundary'], b['turn']
        anchor = _starts(first)
        require(first[0] and turn[0] >= 1 and (turn.diff() >= 0).all()
                and torch.equal(first[1:], turn[1:] >= turn[anchor[:-1]] + actor.duration),
                'Invalid plan boundaries')
        second = turn > turn[anchor]
        features = {k: b[k] for k in ('context', 'moves', 'logits', 'base_value')}
        data = pack(head, **features)
        scores = data[:, FIXED:].reshape(len(game), -1, PLANS).transpose(1, 2).log_softmax(2)
        p = scores.double().softmax(2)
        require(torch.isfinite(p).all(), 'Invalid executor probabilities')
        stats = _interventions(p)
        if behavior:
            manager = data[:, 1:1+PLANS].log_softmax(1)
            reset = second & (actor.mode == RESET)
            posterior = _history(b, scores, manager, reset)
            executed = _information(p, posterior)
            carry = p[torch.arange(len(game)), b['plan']]
            stats.update(executor_bits=executed, history_bits=executed.masked_fill(reset, 0.),
                         carry_reset_tv=(carry-p.mean(1)).abs().sum(1)/2)
        stage = torch.where(first, 0, torch.where(second, 2, 1))
        rows.append((stage, stats))

    require(rows, 'No Runner opportunities')
    stage = torch.cat([s for s, _ in rows])
    values = {k: torch.cat([row[k] for _, row in rows]) for k in rows[0][1]}
    result = {}
    for i, name in enumerate(('first', 'later', 'next', 'all')):
        mask = stage == i if name != 'all' else stage >= 0
        count = int(mask.sum())
        result[name] = dict(count=count, **{k: float(v[mask].mean()) if count else None
                                           for k, v in values.items()})
    return result


def on_menus(actor, other_head):
    """Score another head on each recorded voluntary Runner main menu.

    Average over opportunities, split into the first plan decision, later
    decisions that turn, and all decisions on the following turn. pair_tv
    and draw_change average the six switches between distinct executors.
    bits is mutual information under an independent uniform intervention.
    """
    return _measure(actor, other_head, False)


def dependence(actor):
    """Include the information in the behavior plan given observable history.

    executor_bits conditions the active code on earlier moves. history_bits
    measures the opening code, which loses direct influence upon reset.
    carry_reset_tv compares forcing that actual opening code here to drawing
    a fresh uniform code here, even on histories generated after a reset.
    It does not predict the consequences of replaying a whole turn.
    """
    return _measure(actor, actor.head, True)
