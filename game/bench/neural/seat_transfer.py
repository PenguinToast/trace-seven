"""E1015. Cross-seat transfer through the inherited, clipped AdamW step.

Run seat_transfer.py E983_ATTEMPT with the CPU-only operator environment.
Use only update 16 of each audited base trajectory. Split by deck list,
keeping both seats of each game together. This is a local sensitivity
study, not a learner, checkpoint generator or playing-strength estimate.
"""
from collections import defaultdict
from copy import deepcopy
import json
from pathlib import Path
import sys
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import anchor_sensitivity as base
from dual_report import require


GAMES = 128
MODULES = dict(
    inputs='design text zone kind state piece option send receive local_norm prior phase input_norm',
    latent='queries blocks',
    memory='history context',
    action='source target readout policy',
    value='value',
    mechanics='effects',
)
GROUP = {key: name for name, keys in MODULES.items() for key in keys.split()}


def partition(pairs):
    """Keep repeated registrations on the same side of a two-fold split."""
    connected = {}
    ids = list(range(len(pairs)))
    for i, pair in enumerate(pairs):
        for side, deck in zip(('corp', 'runner'), pair, strict=True):
            require(deck['side'] == side, 'Wrong registration order')
            key = side, deck['identity'], tuple(sorted(deck['cards'].items()))
            other = connected.setdefault(key, i)
            if ids[i] != ids[other]:
                ids = [ids[other] if k == ids[i] else k for k in ids]
    groups = defaultdict(list)
    for i, k in enumerate(ids):
        groups[k].append(i)
    halves = [[], []]
    for indices in sorted(groups.values(), key=len, reverse=True):
        min(halves, key=len).extend(indices)
    require(all(halves), 'No registration-disjoint split')
    return [sorted(h) for h in halves]


def mask(seat, outputs=(0, 1, 4)):
    """Filter derivatives only, keeping the mixed objective's denominators."""
    def hook(module, inputs, result):
        rows = inputs[0][:, 0] == seat
        for i in (0, 1, 4):
            if i >= len(result) or result[i] is None:
                continue
            y = result[i]
            require(y.shape[0] == len(rows), 'Unexpected forward shape')
            keep = rows.view(-1, *([1]*(y.ndim-1))) if i in outputs else torch.zeros_like(y)
            y.register_hook(lambda grad, keep=keep: grad*keep)
    return hook


def measure(net, opt, blocks, learning, hook=None, *, held=False):
    handle = net.register_forward_hook(hook) if hook is not None else None
    try:
        return learning.update(net, opt, blocks, 16, True, False, 0. if held else .003,
                               0. if held else .2, beliefs=False, backward_only=opt is not None)
    finally:
        if handle is not None:
            handle.remove()


def copy_into(params, vector):
    with torch.no_grad():
        for p, v in zip(params, vector.split([p.numel() for p in params]), strict=True):
            p.copy_(v.view_as(p))


def allocate(zero, corp, runner, joint):
    """Average both insertion orders. The zero step includes momentum and decay."""
    return ((corp-zero)+(joint-runner))*.5, ((runner-zero)+(joint-corp))*.5


def effects(net, opt, state, learning, batches):
    deltas = []
    for i, blocks in enumerate(batches):
        # Capture the ordinary step's exact pre-clip derivatives. Repeating
        # a multithreaded CPU backward can change a few FP32 low bits.
        opt.load_state_dict(deepcopy(state))
        before = base.vector(net.parameters())
        control_grad = []
        clip = torch.nn.utils.clip_grad_norm_
        def record(parameters, *args, **kwargs):
            params = list(parameters)
            control_grad.append(base.vector(p.grad for p in params if p.grad is not None))
            return clip(params, *args, **kwargs)
        with patch.object(torch.nn.utils, 'clip_grad_norm_', record):
            learning.update(net, opt, blocks, 16, True, False, .003, .2, beliefs=False)
        active = [(k, p) for k, p in net.named_parameters() if p.grad is not None]
        control = base.vector(p for k, p in active)
        copy_into(tuple(net.parameters()), before)
        params = tuple(p for k, p in active)
        if i == 0:
            require(len(active) == len(state['state']) == 100, 'Unexpected parameter coverage')
            names = [k for k, p in active]
            original = base.vector(params)
        require([k for k, p in active] == names, 'Changed active heads')
        joint, = control_grad
        grads = []
        for seat in range(2):
            measure(net, opt, blocks, learning, mask(seat))
            grads.append(base.vector(p.grad for p in params))
        require((grads[0]+grads[1]-joint).norm() < 3e-5*joint.norm(), 'Incorrect gradient split')

        def trial(g):
            copy_into(params, original)
            opt.load_state_dict(deepcopy(state))
            copy_into([p.grad for p in params], g)
            torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=True)
            opt.step()
            return base.vector(params)-original

        zero = trial(torch.zeros_like(joint))
        corp, runner = [trial(g) for g in grads]
        full = trial(joint)
        left, right = allocate(zero, corp, runner, full)
        require(torch.allclose(left+right, full-zero, atol=1e-11, rtol=1e-6), 'Incomplete allocation')
        copy_into(params, original)
        require(torch.equal(control-original, full), 'Different control update')
        deltas.append(torch.stack([zero, full, left, right]))
    groups = defaultdict(list)
    first = 0
    for name, p in zip(names, params, strict=True):
        groups[GROUP[name.split('.')[0]]].append(slice(first, first+p.numel()))
        first += p.numel()
    return params, original, groups, torch.stack(deltas)


def held_gradient(net, opt, params, blocks, learning, seat, output):
    total = torch.zeros_like(base.vector(params))
    count = 0
    for batch in blocks:
        metrics = measure(net, opt, batch, learning, mask(seat, (output,)), held=True)
        n = int(metrics[0 if output == 0 else 3])
        # Held actor has no entropy or KL. Undo the .25 coefficient on MSE.
        total.add_(base.vector(p.grad for p in params), alpha=n if output == 0 else 4*n)
        count += n
    require(count > 0, 'Empty held target')
    return total/count, count


def subset(changes, slices):
    out = torch.zeros_like(changes)
    for part in slices:
        out[..., part] = changes[..., part]
    return out


@torch.no_grad()
def assess(net, params, original, held, learning, delta, reference=None):
    """Measure direct actor and critic changes, plus exact menu KL in FP64."""
    copy_into(params, original+delta)
    scores = []
    tables = []
    try:
        for seat, blocks in enumerate(held):
            rows = []
            def capture(module, inputs, outputs):
                rows.append(outputs[0].double().log_softmax(1))
            handle = net.register_forward_hook(capture)
            try:
                totals = torch.zeros(4, dtype=torch.float64)
                kl = 0.
                for j, block in enumerate(blocks):
                    metrics = measure(net, None, block, learning, held=True)
                    totals += metrics[[0, 2, 3, 4]].double()
                    if reference is not None:
                        old = reference[seat][j]
                        logs = rows[-1]
                        require(torch.equal(old.isfinite(), logs.isfinite()), 'Changed legal menu')
                        real = [min(16, len(seq.rows)-start) for seq, start in block]
                        valid = (torch.arange(16) < torch.tensor(real)[:, None]).flatten()
                        kl += float(((old-logs).masked_fill(~old.isfinite(), 0.)*old.exp())[valid].sum())
                n, neg, states, error = totals.tolist()
                scores.append([neg/n, error/states, kl/n])
                tables.append(rows)
            finally:
                handle.remove()
    finally:
        copy_into(params, original)
    return np.array(scores), tables


def probe(job, net, state, archived, seqs, learning, penalty, seed, steps, passes, *, halves, selection):
    opt = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=False, foreach=False)
    opt.load_state_dict(deepcopy(state))
    rng = np.random.default_rng(seed)
    require(len(seqs) == 2*GAMES and len(halves) == 2 and min(map(len, halves)) >= 60, 'Wrong deal split')
    for fold, indices in enumerate(halves):
        fit = [seqs[2*i+s] for i in indices for s in range(2)]
        batches = list(learning.batches(fit, 16, 1024, rng, bucket=True))[:12]
        require(len(batches) == 12 and all(len(b) == 64 for b in batches), 'Short sample')
        held = []
        for seat in (0, 1):
            pool = [seqs[2*i+seat] for i in halves[1-fold]]
            require(all(seq.rows[0][4] == seat for seq in pool), 'Seat mismatch')
            held.append(list(learning.batches(pool, 16, 1024, rng, bucket=True))[:6])
        params, original, groups, steps = effects(net, opt, state, learning, batches)
        gradients = []
        counts = []
        for seat in (0, 1):
            pair = [held_gradient(net, opt, params, held[seat], learning, seat, k) for k in (0, 1)]
            gradients.extend(g for g, count in pair)
            counts.append([count for g, count in pair])
        gradient = torch.stack(gradients)
        # Negative gradient dot displacement is a predicted gain on either loss.
        pieces = {}
        for name, slices in groups.items():
            pieces[name] = (-steps @ subset(gradient, slices).T).double().numpy()
        total = (-steps @ gradient.T).double().numpy()
        require(np.allclose(sum(pieces.values()), total, rtol=1e-3, atol=1e-10), 'Incomplete module partition')
        if not selection:
            require(seed == 10040 and fold == 0, 'Select only on A0')
            options = [(float(m[:, source+2, 2*(1-source)].mean()), name, source)
                       for name, m in pieces.items() if name in ('inputs', 'latent', 'memory', 'action')
                       for source in (0, 1)]
            selection.append(min(options)[1:])
        name, source = selection[0]
        chosen = pieces[name][:, source+2, 2*(1-source)]
        print(json.dumps(dict(job=job, fold=fold, fit_games=len(indices), counts=counts,
                              selection=selection[0], adverse=int((chosen<0).sum()),
                              means={k:v.mean(0).tolist() for k,v in dict(pieces, total=total).items()}),
                         allow_nan=False), flush=True)
        mean = steps.mean(0)
        full = mean[1]
        reduced = full - .5*subset(mean[source+2], groups[name])
        def forward(delta, reference=None):
            return assess(net, params, original, held, learning, delta, reference)
        zero = torch.zeros_like(full)
        start, ref = forward(zero)
        again, _ = forward(zero, ref)
        require(np.array_equal(start, again), 'Unstable zero-step measurement')
        control = forward(full, ref)[0]-start
        altered = forward(reduced, ref)[0]-start
        weights = np.array(counts)[:, 0]
        scale = float(np.sqrt((weights @ altered[:, 2])/(weights @ control[:, 2])))
        require(.1 < scale < 10, 'Degenerate KL match')
        equal = forward(full*scale, ref)[0]-start
        ratio = float((weights @ equal[:, 2])/(weights @ altered[:, 2]))
        print(json.dumps(dict(job=job, fold=fold, module=name, source=source, scale=scale,
                              kl_ratio=ratio, predicted=(-gradient @ (reduced-full)).tolist(),
                              full=control.tolist(), reduced=altered.tolist(), matched=equal.tolist()),
                         allow_nan=False), flush=True)
        del steps


def run(attempt):
    from functools import partial
    halves, selection = [], []
    fresh = base.fresh
    def remember(files, job, lane, learning, games):
        result = fresh(files, job, lane, learning, games)
        pairs = json.loads(files[lane+'/0016.json'])['pairs']
        require(games == GAMES and len(pairs) == 432, 'Expected indexed registrations')
        halves[:] = partition(pairs[:games])
        return result
    with patch.object(base, 'fresh', remember):
        base.run(attempt, 1, None, games=GAMES, probe=partial(probe, halves=halves, selection=selection))


if __name__ == '__main__':
    run(Path(sys.argv[1]).absolute())
