"""E1309. Average the manager PPO term over codes consistent with the recorded moves.

For a frozen behavior policy, observe the game but integrate out the
private plan draws. Only Runner main actions depend directly on the
code. Manager advantages use the pre-draw critic on manager boundaries
and terminal reward, so they are fixed given this record. This argument
does not apply to the executor's code-dependent GAE. Never plug a future
posterior into action selection or recompute it during a PPO epoch.
"""
from hashlib import sha256
from math import isfinite

import torch

from checkpoint_window import require
from option_batch import FIXED, pack
from option_policy import PLANS, _level
from option_play import batch


def posterior(first, prior, likelihood):
    """One posterior per boundary, using all main actions in that window only."""
    require(first.ndim == 1 and first.dtype == torch.bool and len(first) and first[0]
            and prior.shape == likelihood.shape == (len(first), PLANS)
            and torch.isfinite(prior).all() and torch.isfinite(likelihood).all(),
            'Invalid plan history')
    total = torch.zeros_like(prior[first], dtype=torch.float64)
    # The shared part of the log-likelihood cancels. Center before summing
    # to recover the exact prior for four identical executor distributions.
    relative = likelihood.double()-likelihood[:, :1].double()
    total.index_add_(0, first.long().cumsum(0)-1, relative)
    return (prior[first].double() + total).softmax(1)


def moments(context, advantage, prior, post):
    """Squared norm of conditional mean and conditional variance of a window's score gradient.

    The gradient of log p(k|x) w.r.t. the four manager rows and biases is
    (one_hot(k) - p) outer [x, 1]. Include the advantage. Measure at the
    behavior policy before clipping, entropy, averaging or the optimizer.
    """
    scale = advantage.double().square() * (context.double().square().sum(1)+1.)
    mean2 = scale*(post-prior).square().sum(1)
    variance = scale*(1.-post.square().sum(1)).clamp_min(0.)
    return mean2, variance


def fingerprint(head):
    """Capture all behavior rows, including codes that may never be sampled."""
    digest = sha256()
    for name, tensor in sorted(head.state_dict().items()):
        digest.update(repr((name, tuple(tensor.shape), str(tensor.dtype))).encode())
        digest.update(tensor.contiguous().numpy().tobytes())
    return digest.hexdigest()


@torch.no_grad()
def targets(player, rows, *, behavior):
    """Freeze the posterior before shuffling and verify the original action likelihoods."""
    require(fingerprint(player.head) == behavior, 'Changed behavior head')
    require(player.mode == 2 and len(rows) == sum(map(len, player.records)), 'Expected two-turn Hold histories')
    n = count = 0
    mean2 = variance = shift = 0.
    for game in player.records:
        if not game:
            continue
        b = batch(game)
        index = torch.arange(len(game))
        first = b['boundary']
        start = (index*first).cummax(0).values
        require(first[0] and torch.equal(b['option'], b['plan'][start])
                and torch.equal(first[1:], b['turn'][1:] >= b['turn'][start[:-1]]+2),
                'Discontinuous plan')
        packet = pack(player.head, **{k: b[k] for k in ('context', 'moves', 'logits', 'base_value')})
        manager = packet[:, 1:1+PLANS].log_softmax(1)
        action = packet[:, FIXED:].reshape(len(game), -1, PLANS).transpose(1, 2).log_softmax(2)
        likelihood = action[index, :, b['action']]
        require((likelihood[index, b['option']]-b['old_logp']).abs().max() < .0001
                and ((manager[index, b['plan']]-b['old_manager_logp'])*first).abs().max() < .0001,
                'Stale manager or executor probabilities')
        prior = manager[first].double().softmax(1)
        # Match the original categorical sampler's double normalization over legal moves.
        post = posterior(first, manager, action.double().log_softmax(2)[index, :, b['action']])
        advantage = torch.stack([r['manager_advantage'] for r in rows[n:n+len(game)]])
        m, v = moments(b['context'][first], advantage[first], prior, post)
        mean2 += float(m.sum())
        variance += float(v.sum())
        shift += float((post-prior).abs().sum())/2
        count += len(post)
        target = torch.zeros_like(manager)
        target[first] = post.float()
        for j in range(len(game)):
            row = rows[n+j]
            require(row['action'] == b['action'][j] and row['boundary'] == first[j]
                    and row['option'] == b['option'][j] and torch.equal(row['context'], b['context'][j]),
                    'Expected original on-policy order')
            row.update(old_prior=manager[j], posterior=target[j])
        n += len(game)
    require(count and isfinite(mean2+variance), 'Missing or invalid manager updates')
    return dict(windows=count, mean2=mean2, variance=variance, tv=shift/count,
                removed=variance/(mean2+variance) if mean2+variance else None)


def grouped(net, b):
    """E1311. Sum the four alternatives before differentiating one log-softmax.

    Repeating each identical manager row four times can leave small
    numerical cancellation errors in FP32. Adam can amplify those errors.
    Keep the conditionals paired with a single normalization per window.
    """
    z, v, manager, base = net(b['context'], b['moves'], b['logits'], b['base_value'], b['option'])
    loss, metrics = _level(z, v, b['action'], b['old_logp'], b['advantage'], b['returns'], torch.ones_like(v))
    mass = b['posterior'].detach()
    active = b['boundary'].float()
    require((mass >= 0).all() and torch.allclose(mass.sum(1), active), 'Invalid posterior mass')
    count = active.sum()
    denominator = count.clamp_min(1)
    logp = manager.log_softmax(1)
    delta = logp - b['old_prior'].detach()
    ratio = delta.exp()
    adv = b['manager_advantage'][:, None]
    policy = -(mass * torch.minimum(ratio*adv, ratio.clamp(.8, 1.2)*adv)).sum()/denominator
    value = (active*(base-b['manager_returns']).square()).sum()/denominator
    entropy = -(active[:, None] * logp.exp() * logp).sum()/denominator
    with torch.no_grad():
        kl = (mass * (torch.expm1(delta)-delta)).sum()/denominator
        clip = (mass * ((ratio-1.).abs() > .2)).sum()/denominator
        metrics.update(manager_count=count, manager_policy=policy.detach(), manager_value=value.detach(),
                       manager_entropy=entropy.detach(), manager_kl=kl, manager_clip_fraction=clip)
    return loss + (policy+.25*value-.003*entropy), metrics


def objective(net, b):
    """Integrate the clipped old-to-new ratio per option, then average over windows."""
    z, v, manager, base = net(b['context'], b['moves'], b['logits'], b['base_value'], b['option'])
    loss, metrics = _level(z, v, b['action'], b['old_logp'], b['advantage'], b['returns'], torch.ones_like(v))
    window = b['boundary'].float()
    mass = b['posterior'].detach().T.flatten()
    require((mass >= 0).all() and torch.allclose(b['posterior'].sum(1), window), 'Invalid posterior mass')
    ids = torch.arange(PLANS, device=z.device).repeat_interleave(len(z))
    # Match the per-window normalization even when a minibatch has no boundaries.
    extra, plan = _level(manager.repeat(PLANS, 1), base.repeat(PLANS), ids,
                         b['old_prior'].detach().T.flatten(), b['manager_advantage'].repeat(PLANS),
                         b['manager_returns'].repeat(PLANS), mass)
    metrics.update(('manager_'+k, value) for k, value in plan.items())
    return loss+extra, metrics
