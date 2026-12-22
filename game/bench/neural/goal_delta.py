"""E1423. Can a Runner steer two turns toward a learned visible change?

Run goal_delta.py from operator game/ with CUDA hidden and one BLAS thread.
Learn only from the E1232/E1330 fitting rows. Read E1295 after fitting to
score all four commands on independently played alternatives. No search,
teacher, explicit tactical target or update to the running policies.
"""
from collections import defaultdict
from io import BytesIO
import json
import os
from pathlib import Path
from types import SimpleNamespace
import sys

import numpy as np
import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import opening_value
import opening_transfer
from plan_actions import checked, PINS
from option_clock import _boundary
import turn_resources as resources

SEED = 1423
CODES = 4


def windows(game, turn):
    """Same public clock as option_clock.Clock(2). Missing rounds never extend a code."""
    require(len(game) and game.shape == turn.shape and game.ndim == 1 and
            (np.diff(game) >= 0).all() and (turn >= 1).all(), 'Bad Runner histories')
    roots, anchor, previous = [], None, 0
    for i, t in enumerate(turn):
        if i == 0 or game[i] != game[i-1]:
            anchor, previous = None, 0
        if _boundary(int(t), previous, anchor, 2):
            roots.append(i)
            anchor = int(t)
        previous = int(t)
    roots = np.array(roots)
    group = np.repeat(np.arange(len(roots)), np.diff(np.r_[roots, len(game)]))
    phase = (turn-turn[roots[group]]).astype(int)
    require(np.isin(phase, (0, 1)).all(), 'Wrong executor clock')
    return roots, group, phase


def changes(turn, levels, starts, turns, states, valid):
    """Opening-relative deltas at exactly +1 and +2, with no imputed boards."""
    wanted = turn[..., None, None] + np.array([1, 2])[:, None]
    match = (turns[..., None, :] == wanted) & valid[..., None, :]
    require((match.sum(-1) <= 1).all(), 'Duplicate future opening')
    end = np.einsum('...ht,...tf->...hf', match, np.arcsinh(states.astype(float)))
    seen = match.any(-1)
    delta = end - np.arcsinh(levels[starts].astype(float))[..., None, :]
    return np.where(seen[..., None], delta, 0.), seen


def prototypes(delta, seen, train):
    """Four seeded k-means++ centers from complete fitting windows only.

    With one future, assign using that horizon only. With neither, teach
    every code the logged actions in proportion to its fitted prevalence.
    No code receives a special label for an early end.
    """
    x = delta[train & seen.all(1)]
    require(len(x) >= CODES and np.isfinite(x).all(), 'Missing complete fit windows')
    scale = np.maximum(.1, np.sqrt(np.mean(x*x, axis=0)))
    x = x/scale
    rng = np.random.default_rng(SEED)
    centers = x[rng.integers(len(x), size=1)]
    while len(centers) < CODES:
        d = ((x[:, None]-centers)**2).sum((2, 3)).min(1)
        require(d.sum() > 0, 'Too few distinct endpoints')
        centers = np.concatenate((centers, x[rng.choice(len(x), size=1, p=d/d.sum())]))
    for _ in range(100):
        assigned = ((x[:, None]-centers)**2).sum((2, 3)).argmin(1)
        prior = np.bincount(assigned, minlength=CODES)/len(x)
        require((prior > 0).all(), 'Empty goal')
        new = np.stack([x[assigned == i].mean(0) for i in range(CODES)])
        if np.array_equal(new, centers):
            break
        centers = new
    else:
        raise ValueError('Unstable goals')
    distance = ((delta[:, None]/scale-centers)**2).sum(3)
    labels = np.eye(CODES)[(distance*seen[:, None]).sum(2).argmin(1)]
    labels[~seen.any(1)] = prior
    return centers, scale, prior, labels


def shuffled(train, learner, group, phase, seen):
    """Preserve the exact code mass by learner, phase, size and endpoint availability."""
    buckets = defaultdict(list)
    sizes = np.stack([np.bincount(group, weights=phase == i) for i in range(2)], axis=1)
    for i in np.flatnonzero(train):
        buckets[learner[i], *sizes[i], *seen[i]].append(i)
    rng = np.random.default_rng(SEED)
    perm = np.arange(len(train))
    for bucket in buckets.values():
        perm[bucket] = rng.permutation(bucket)
    return perm


class Executor(nn.Module):
    """Legal scores from the current move features and public phase only.

    For live use pass the frozen policy's masked log probabilities as base
    and sample from the column of the chosen code. Padded logits stay -inf.
    """
    def __init__(self, width=192):
        super().__init__()
        self.weight = nn.Parameter(torch.zeros(2, CODES, width))

    def forward(self, moves, base, phase):
        shifts = torch.nn.functional.linear(moves, self.weight.flatten(0, 1))
        shift = shifts.unflatten(-1, (2, CODES))[torch.arange(len(phase)), :, phase]
        return (base[:, :, None]+shift).log_softmax(1)


def train_heads(data, logged, phase, rows, labels):
    """Use the exact same three epochs and menus for both fit arms."""
    widths = data['n']
    start = np.r_[0, widths.cumsum()[:-1]]
    features = torch.from_numpy(data['z'])
    mass = torch.from_numpy(data['p'])
    require((widths > 1).all() and (logged >= 0).all() and (logged < widths).all()
            and len(features) == len(mass) == widths.sum()
            and (data['p'][start+logged] > 0).all(), 'Unavailable recorded action')

    def batch(ix):
        offset = np.arange(widths[ix].max())
        present = offset < widths[ix, None]
        at = torch.from_numpy(np.where(present, start[ix, None]+offset, 0))
        p = torch.where(torch.from_numpy(present), mass[at], 0.)
        require(torch.equal(p.sum(1), torch.ones(len(ix))), 'Invalid partition')
        return features[at].float(), p.log(), torch.from_numpy(phase[ix])

    nets = [Executor() for _ in labels]
    opt = torch.optim.AdamW([p for net in nets for p in net.parameters()], lr=.002)
    rng = np.random.default_rng(SEED)
    for _ in range(3):
        order = rng.permutation(rows)
        for begin in range(0, len(order), 256):
            ix = order[begin:begin+256]
            args = batch(ix)
            opt.zero_grad(set_to_none=True)
            loss = 0.
            for head, weights in zip(nets, labels, strict=True):
                picked = head(*args)[torch.arange(len(ix)), logged[ix]]
                loss -= (picked*torch.from_numpy(weights[ix]).float()).sum(1).mean()
            require(torch.isfinite(loss), 'Invalid logged probability')
            loss.backward()
            opt.step()
    return nets, batch


def beliefs(logs, group, prior):
    """Integrate out goals using earlier main actions of this window only."""
    start = np.maximum.accumulate(np.where(np.r_[True, np.diff(group) != 0],
                                           np.arange(len(group)), 0))
    sums = np.vstack((np.zeros(CODES), logs.cumsum(0)))[:-1]
    weight = np.log(prior)+sums-sums[start]
    return np.exp(weight-np.logaddexp.reduce(weight, axis=1)[:, None])


def summarize(keys, matrix):
    """Paired 95% intervals over 144 held registrations, keeping all four fits together."""
    ids, group = np.unique(keys, return_inverse=True)
    require(np.array_equal(ids, np.arange(0, 430, 3)), 'Missing held registration')
    draws = np.random.default_rng(SEED).multinomial(len(ids), np.full(len(ids), 1/len(ids)), 10000)
    count = draws @ np.bincount(group)
    result = {}
    for name, x in matrix.items():
        totals = np.bincount(group, weights=x)
        result[name] = [float(x.mean()), *np.quantile((draws @ totals)/count, [.025, .975]).tolist()]
    return result


@torch.inference_mode()
def reconstruction(nets, batch, logged, ix, group, phase, prior, labels, keys):
    """Predict the next logged action. A hindsight label is a separate diagnostic."""
    scores = {}
    for name, net in zip(('goal', 'shuffle'), nets, strict=True):
        played, sensitivity = [], []
        for rows in np.array_split(ix, (len(ix)+511)//512):
            args = batch(rows)
            logs = net(*args)
            chosen = np.arange(len(rows)), logged[rows]
            played.append((logs[chosen]-args[1][chosen][:, None]).double().numpy())
            p = logs.exp().double().numpy()
            sensitivity.append(.5*(abs(p-(p@prior)[..., None])@prior).sum(1))
        gain = np.concatenate(played)
        for rule, groups in [('keep', group), ('redraw', 2*group+phase)]:
            posterior = beliefs(gain, groups[ix], prior)
            scores[name+'_'+rule] = np.log((np.exp(gain)*posterior).sum(1))
        scores[name+'_hindsight'] = (gain*labels[group[ix]]).sum(1)
        scores[name+'_tv'] = np.concatenate(sensitivity)
    scores['goal_minus_shuffle'] = scores['goal_keep']-scores['shuffle_keep']
    scores['keep_minus_redraw'] = scores['goal_keep']-scores['goal_redraw']
    scores['hindsight_difference'] = scores['goal_hindsight']-scores['shuffle_hindsight']
    return [dict(rows=int((phase[ix] == i).sum()), **summarize(keys[ix][phase[ix] == i],
                 {k: v[phase[ix] == i] for k, v in scores.items()})) for i in range(2)]


def steering(prob_a, contrast, valid):
    """Uniform external commands versus independent draws with identical A frequency.

    contrast[d, game, horizon, code] is loss(B) - loss(A). Keep a zero
    difference on unavailable pairs. No command uses a subsequent board.
    """
    require(prob_a.shape == (contrast.shape[1], CODES) and contrast.shape[:-1] == valid.shape
            and (prob_a >= 0).all() and (prob_a <= 1).all(), 'Invalid command experiment')
    centered = prob_a - prob_a.mean(1, keepdims=True)
    return ((contrast * centered[None, :, None]).mean(-1)*valid).mean(0)


def distances(delta, centers, scale):
    """Two opening-relative endpoints and a secondary second-round-only change.

    Put the first endpoint on the second endpoint's scale before subtracting.
    The paired increment requires both observations on both branches.
    """
    actual = delta/scale
    def extend(x):
        increment = x[..., 1, :]-x[..., 0, :]*(scale[0]/scale[1])
        return np.concatenate((x, increment[..., None, :]), axis=-2)
    loss = ((extend(actual)[..., None, :]-extend(centers).transpose(1, 0, 2))**2).mean(-1)
    return loss


def movement(delta, seen, centers, scale):
    paired = seen.all(2)
    return distances(delta, centers, scale), np.concatenate((paired, paired.all(2, keepdims=True)), axis=2)


@torch.inference_mode()
def alternatives(folder, nets, centers, scale):
    """Change just the opening, preserving every archived subsequent policy."""
    entries, moves, z, mass = opening_transfer.queries(folder, PINS)
    # Condition each command on these same two legal proposals.
    policy = []
    for net in nets:
        scores = net(z, mass.log(), torch.zeros(len(moves), dtype=torch.long))
        restricted = scores[torch.arange(len(moves))[:, None], moves]
        policy.append(restricted.double().softmax(1)[:, 0].numpy())
    # Only now access the realized futures for offline scoring.
    data = [resources.delayed_state.read(folder, i, pin) for i, pin in enumerate(resources.CAPTURES)]
    held = np.arange(430) % 3 == 0
    ids = np.tile(np.flatnonzero(held), 4)
    active = np.concatenate([part['active'][held] for part in data])
    require(entries == [(i//144, ids[i]) for i in np.flatnonzero(active)] and len(entries) == 557,
            'Changed held alternatives')
    turns, root = (np.concatenate([d[k][held] for d in data]) for k in ('turn', 'root'))
    future, states, valid = (np.concatenate([d[k][:, held, :, 1:] for d in data], axis=1)
                             for k in ('turns', 'states', 'seen'))
    delta, seen = changes(turns[None, :, None], root, np.arange(len(root))[None, :, None],
                          future, states, valid)
    require(delta.shape == (3, 576, 2, 2, 14) and not seen[:, ~active].any(), 'Bad future table')
    loss, paired = movement(delta, seen, centers, scale)
    effects, baseline = {}, {}
    for key, probability in zip(('goal', 'shuffle'), policy, strict=True):
        full = np.zeros((len(ids), CODES))
        full[active] = probability
        effects[key] = steering(full, loss[:, :, 1]-loss[:, :, 0], paired)
        # Independent check: cross every command with every executor code.
        p = full[None, :, None, None, :]
        cost = p*loss[:, :, 0, :, :, None]+(1-p)*loss[:, :, 1, :, :, None]
        blind = cost.mean((-1, -2))
        aligned = np.diagonal(cost, axis1=-1, axis2=-2).mean(-1)
        require(np.allclose(((blind-aligned)*paired).mean(0), effects[key], atol=1e-12, rtol=0.),
                'Different direct estimate of command alignment')
        baseline[key] = (blind*paired).mean((0, 1)).tolist()
    effects['difference'] = effects['goal']-effects['shuffle']
    return dict(games=len(ids), eligible=len(entries), draws=len(delta), both=paired.sum((0, 1)).tolist(),
                blind=baseline, gain=[summarize(ids, {k: v[:, j] for k, v in effects.items()})
                                      for j in range(3)])


def prepare(folder):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    data, _, _, logged, residual = opening_value.dataset(folder)
    game, turn, keys = (data[k] for k in ('game', 'turn', 'match'))
    with np.load(BytesIO(checked(folder/resources.menu.capture.FILE, resources.menu.PIN)), allow_pickle=False) as z:
        states = z['state']
    require(np.array_equal(states[:, 0], turn) and np.array_equal(game % 430, keys)
            and np.array_equal(np.unique(game), np.arange(1720)), 'Different E1330 observation order')
    levels = states[:, resources.FIELDS]
    roots, group, phase = windows(game, turn)
    later = resources.successors(game, turn)[roots]
    at = later.clip(min=0)
    delta, seen = changes(turn[roots], levels, roots, turn[at], levels[at], later >= 0)
    train = keys[roots] % 3 != 0
    require(np.array_equal(train[group], keys % 3 != 0), 'Split a registration')
    fit, check = (np.flatnonzero(train[group] == flag) for flag in (True, False))
    require((len(fit), len(check)) == (68420, 33396), 'Changed holdout')
    centers, scale, prior, labels = prototypes(delta, seen, train)
    perm = shuffled(train, game[roots]//430, group, phase, seen)
    nets, batch = train_heads(data, logged, phase, fit, [labels[group], labels[perm[group]]])
    return SimpleNamespace(nets=nets, batch=batch, data=data, residual=residual, logged=logged, check=check, keys=keys,
                           group=group, phase=phase, roots=roots, train=train, prior=prior, labels=labels,
                           changed=int((labels != labels[perm]).any(1).sum()), delta=delta, seen=seen,
                           centers=centers, scale=scale)


def report(folder):
    s = prepare(folder)
    windows_by_count = [np.bincount(s.seen[s.train == flag].sum(1), minlength=3).tolist()
                        for flag in (True, False)]
    return dict(prior=s.prior.tolist(), changed=s.changed, windows=windows_by_count,
                phases=reconstruction(s.nets, s.batch, s.logged, s.check, s.group, s.phase,
                                      s.prior, s.labels, s.keys),
                alternatives=alternatives(folder, s.nets, s.centers, s.scale))


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
