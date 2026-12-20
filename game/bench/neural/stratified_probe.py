"""Screen stratified action draws on pinned, teacher-free E588 training rows.

Run from game/ with CUDA hidden and one BLAS thread. No simulation or fitting
of the policy. For each observed dispatch, intervene on just this draw, then
let each game continue independently. The change in the conditional second
moment of the summed gradient equals the change in its variance trace because
each marginal is preserved. Report that change relative to individual row
energy. This cannot estimate repeated coupling, inter-frame covariance, or
the effects of PPO clipping and updates. FP32 approximates the BF16 actor.
"""
from collections import defaultdict
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np
import torch
import torch.nn.functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from menu_gradient import PINS, reply
from paired_credit import advantage


def groups(frame, seat, kinds, phase, mode):
    """Stable dispatch order. Only contemporaneous, pre-draw fields enter."""
    require(mode in ('typed', 'phase', 'seat'), 'Unknown grouping')
    bins = defaultdict(list)
    for i, (tick, side, (a, b), stage) in enumerate(zip(frame, seat, kinds, phase, strict=True)):
        require(a != b, 'Only distinct typed binary actions')
        key = (a, b) if mode == 'typed' else (stage,) if mode == 'phase' else ()
        bins[tick, side, key].append(i)
    for rows in bins.values():
        while len(rows) >= 2:
            size = 1 << (min(32, len(rows)).bit_length()-1)
            yield rows[:size]
            rows = rows[size:]


def ratio_change(size, p, pick, i, j):
    """Joint probability under stratification / independent probability, minus one.

    q[r,k] is the chance that row r's observed draw came from stratum k
    under independent uniforms. The new law conditions two independent
    stratum IDs on being different, leaving both jitters independent.
    """
    require(size in (2, 4, 8, 16, 32) and np.all((p > 0) & (p < 1))
            and np.isin(pick, (0, 1)).all(), 'Invalid binary draws')
    overlaps = np.clip(size*p[:, None]-np.arange(size), 0., 1.)
    q = np.where(pick[:, None] == 0, overlaps, 1.-overlaps)
    q /= q.sum(1, keepdims=True)
    return (1.-size*np.einsum('ij,ij->i', q[i], q[j]))/(size-1)


def dispatch(scores, choices, width, data, lane):
    """Recover active slots and archived choice indices including forced rows."""
    # E510 retains all but the two final lesson games. Dropping those two
    # cannot affect any other refill. Verify every emitted game in order.
    lengths = np.array([len(row) for row in choices[:-2]])
    slots = np.arange(min(width, len(lengths)))
    waiting = len(slots)
    frames = []
    while len(slots):
        frames.append(slots.copy())
        lengths[slots] -= 1
        open_slots = np.flatnonzero(lengths[slots] == 0)[:len(lengths)-waiting]
        slots[open_slots] = np.arange(waiting, waiting+len(open_slots))
        waiting += len(open_slots)
        slots = slots[lengths[slots] > 0]
    game = np.concatenate(frames)
    require(np.array_equal(game, scores[:, 0]), 'Wrong E510 dispatch order')
    tick = np.repeat(np.arange(len(frames)), list(map(len, frames)))
    pick = np.empty_like(game)
    pick[game.argsort(kind='stable')] = np.concatenate(choices[:-2])
    active = np.isin(game, reply.games(lane)) & (scores[:, 2] > 1)
    require(((pick >= 0) & (pick < scores[:, 2])).all() and
            np.array_equal(scores[active, :4], np.column_stack(
                [data[k] for k in ('game', 'seat', 'count', 'phase')])), 'Wrong E588 row alignment')
    return tick[active], pick[active]


def ordered(mass, prob, pick):
    """Recover menu order independently of which action was selected.

    E588 retained typed masses in kind order. A unique match of the archived
    index's probability to a typed mass gives a permutation back to CDF
    order. Eligibility and tie exclusion depend on pre-choice masses only.
    """
    require(mass.ndim == 2 and (mass >= 0).all() and (np.count_nonzero(mass, axis=1) == 2).all()
            and np.isin(pick, (0, 1)).all(), 'Expected distinct binary actions')
    kinds = np.nonzero(mass)[1].reshape(-1, 2)
    probs = np.take_along_axis(mass, kinds, axis=1)
    match = abs(probs-prob[:, None]) < 1e-6
    require((match.sum(1) == 1).all(), 'Ambiguous typed probability')
    reverse = ~match[np.arange(len(pick)), pick]
    kinds[reverse] = kinds[reverse, ::-1]
    probs[reverse] = probs[reverse, ::-1]
    return kinds, probs[:, 0]


def factors(x, seat, weights):
    """Rank-one factors of each logit's shared policy.1.weight gradient."""
    x = torch.as_tensor(x, dtype=torch.float64)
    w, b, linear, bias, project = weights
    h = F.layer_norm(x, (x.shape[-1],), w, b)
    z = F.linear(h, linear, bias)
    out = project[seat, None]
    logits = (F.gelu(z)*out).sum(-1)
    # Per-seat output biases cancel in each contrast.
    d = torch.ops.aten.gelu_backward.default(out.expand_as(z), z)
    return h.numpy(), d.numpy(), logits.softmax(1)[:, 0].numpy()


def dot(h, d, i, j):
    """Frobenius inner products between logit-contrast gradients, in tiles."""
    result = np.zeros(len(i))
    for offset in range(0, len(i), 1024):
        block = slice(offset, offset+1024)
        for a in (0, 1):
            for b in (0, 1):
                def inner(x):
                    return np.einsum('ij,ij->i', x[i[block], a], x[j[block], b])
                result[block] += (1 if a == b else -1)*inner(h)*inner(d)
    return result


def prepare(data, frame, pick, weights):
    # Advantage uses the whole same-seat history, not the binary subset.
    credit = np.empty(len(pick))
    keys = data['game']*2+data['seat']
    for key in np.unique(keys):
        ix = np.flatnonzero(keys == key)
        credit[ix] = advantage(data['v'][ix].astype(float), data['z'][ix[0]])
    mass = data['mass']
    top = mass.max(1)
    ix = np.flatnonzero((data['count'] == 2) & (np.count_nonzero(mass, axis=1) == 2)
                        & (top > .50001) & (top < .999))
    seat, pick, prob = data['seat'][ix], pick[ix], data['prob'][ix].astype(float)
    kinds, p = ordered(mass[ix], prob, pick)
    mean, chosen = data['mean'][ix].astype(float), data['chosen'][ix].astype(float)
    x = np.stack((mean+chosen, mean-chosen*(prob/(1.-prob))[:, None]), axis=1)
    x[pick == 1] = x[pick == 1, ::-1]
    h, d, check = factors(x, seat.astype(np.int64), weights)
    err = float(abs(check-p).max())
    require(err < 1e-4, 'Policy reconstruction mismatch '+str(err))
    return dict(frame=frame[ix], seat=seat, phase=data['phase'][ix], kinds=kinds,
                p=p, pick=pick, h=h, d=d, c=credit[ix]*((pick == 0)-p), err=err)


def centered(test, train):
    """Subtract a fixed conditional gradient estimate learned on the other lane.

    E[ratio_change | either action] = 0. Any pre-draw prediction therefore
    preserves the pairwise expectation. Shrink sparse bins toward zero.
    """
    def key(rows):
        a, b = rows['kinds'].T
        return ((rows['seat']*reply.KINDS+a)*reply.KINDS+b)*8+(rows['p']*8).astype(int)
    keys = key(train)
    size = 2*reply.KINDS**2*8
    means = np.bincount(keys, train['c'], minlength=size)/(np.bincount(keys, minlength=size)+32)
    return test['c']-means[key(test)]


def measure(test, train, mode):
    seat, h, d, p, pick, c = (test[k] for k in ('seat', 'h', 'd', 'p', 'pick', 'c'))
    residual = centered(test, train)
    indices = np.arange(len(seat))
    energy = c*c*dot(h, d, indices, indices)
    paired = np.zeros(len(seat), dtype=bool)
    results = np.zeros((2, 2))
    by_size = defaultdict(list)
    for group in groups(test['frame'], seat, test['kinds'], test['phase'], mode):
        by_size[len(group)].append(group)
    for size, rows in by_size.items():
        ids = np.asarray(rows)
        paired[ids] = True
        left, right = np.triu_indices(size, 1)
        i, j = ids[:, left].ravel(), ids[:, right].ravel()
        weight = 2*ratio_change(size, p, pick, i, j)*dot(h, d, i, j)
        for column, value in enumerate((c, residual)):
            results[:, column] += np.bincount(seat[i], weight*value[i]*value[j], minlength=2)
    return np.column_stack((np.bincount(seat), np.bincount(seat[paired], minlength=2),
                            np.bincount(seat, energy), np.bincount(seat, energy*paired), results))


def load(job, pin):
    files = reply.transfer.inputs(job, reply.ROOT)
    state = torch.load(BytesIO(files['scratch.pt']), map_location='cpu', weights_only=True)
    require(state['metadata']['teacher_free'] is True, 'Wrong lineage')
    weights = [state['model']['policy.'+key].double() for key in
               ('0.weight', '0.bias', '1.weight', '1.bias', '3.weight')]
    raw = (reply.ROOT/'update-e510'/f'{job}-1.npz').read_bytes()
    require(sha256(raw).hexdigest() == reply.TABLES[job], 'Wrong E510 scores')
    tables, _ = reply.read(job, reply.DEST/f'{job}.npz', pin)
    with np.load(BytesIO(raw), allow_pickle=False) as scores:
        for lane, data in enumerate(tables):
            spec = json.loads(files[f'lane{lane}/0000.json'])
            choices = json.loads(files[f'lane{lane}/0000.choices.json'])
            frame, pick = dispatch(scores[f'lane{lane}'], choices, spec['parallel'], data, lane)
            tables[lane] = prepare(data, frame, pick, weights)
    return tables


def summary(rows):
    result = {}
    for side, (n, paired, energy, cover, delta, residual) in zip(('corp', 'runner'), rows, strict=True):
        result[side] = dict(eligible=int(n), paired=int(paired), paired_energy_fraction=cover/energy,
                            delta_fraction=delta/energy, centered_fraction=residual/energy)
    return result


def main():
    torch.set_num_threads(1)
    totals = {}
    for job, pin in PINS.items():
        lanes = load(job, pin)
        report = dict(job=job, max_probability_error=max(row['err'] for row in lanes))
        for mode in ('typed', 'phase', 'seat'):
            rows = sum(measure(lanes[i], lanes[1-i], mode) for i in (0, 1))
            report[mode] = summary(rows)
            totals[mode] = totals.get(mode, 0)+rows
        print(json.dumps(report, allow_nan=False), flush=True)
    print(json.dumps(dict(pooled={mode: summary(rows) for mode, rows in totals.items()}), allow_nan=False))


if __name__ == '__main__':
    main()
