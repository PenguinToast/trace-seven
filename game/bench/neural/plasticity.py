"""E744. Can later Scratch checkpoints still learn the same fresh functions?

From game/ run opening_inputs.py once and then plasticity.py --seed SEED.
Only CPU copies are updated. No rollout, result, selected move or saved policy.
"""
import argparse
from contextlib import ExitStack
from dataclasses import dataclass
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import model
import opening_inputs as data
from stream_fixture import require


OPENINGS = '9efe9cdbadba211fabff8750ab4035ce55206782fc01854e74a1d33ca162a067'
SOURCES = dict(
    a0=('cross-e651/a0.pt', '8533ea2967016bb57c882dcc6e0c3a7974a1107055d17a4be16efa38044d1a39'),
    a1=('after-e699/graph/a-graph/0143.pt', 'ecae91395d5cc0412cdf5a5aa5965cb7fcbf1608c217a9cc1bfce765e15fc488'),
    b0=('cross-e651/b1.pt', 'bdf2a3042088c085bd7b4028e96f96b9c5768d740571ebb9307e592b95439e36'),
    b1=('after-e699/graph/b-graph/0143.pt', 'b1f0fa136147668d6ae2410497f0bf48a5e429d69d182a3d3dfde9dab24e7575'))
FIT = 8
RMS = .25
CONFIG = dict(width=192, depth=3, mechanics=True)


def policy(key, spec=None):
    path, pin = SOURCES[key]
    raw = (Path('.neural') / path).read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed Scratch checkpoint')
    if spec is None:
        spec = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')['schema']
    net, state = model.load(BytesIO(raw), spec, 'cpu')
    require(state['metadata']['teacher_free'] is True and net.config == CONFIG
            and spec['profile'] == 'manual-compact-9-pass', 'Unexpected policy')
    return net


@dataclass
class Batch:
    inputs: tuple
    seat: torch.Tensor
    legal: torch.Tensor
    active: torch.Tensor


def batches(spec):
    with np.load(data.ARCHIVE, allow_pickle=False) as f:
        ids, sizes, words = f['ids'], f['sizes'], f['rows']
    require(data.fingerprint(ids, sizes, words) == OPENINGS and len(ids) == len(set(ids)) == 128
            and sizes.sum() == len(words) and len(sizes) == 128*2*data.STEPS, 'Changed opening inputs')
    rows = np.split(words, sizes.cumsum()[:-1])
    stride = 8*2*data.STEPS
    result = []
    for i in range(0, len(rows), stride):
        part = rows[i:i+stride]
        inputs = model.batch_rows(part, 'cpu', spec)
        seat = inputs[0][:, 0].long()
        legal = inputs[2][:, :, 1] != 0
        active = legal.sum(1) > 1
        require(torch.equal(seat, torch.arange(2).repeat(8).repeat_interleave(data.STEPS))
                and legal.sum(1).tolist() == [int(r[1]) for r in part], 'Mixed seats or menu loss')
        result.append(Batch(inputs, seat, legal, active))
    return result


def centered(x, mask):
    # Legal logit differences do not depend on a menu-wide offset.
    x = x.masked_fill(~mask, 0.)
    return (x - x.sum(1, keepdim=True)/mask.sum(1, keepdim=True)).masked_fill(~mask, 0.)


def outputs(net, batch):
    # Read the value before tanh, so a saturated initial output can move as far
    # as any other. Keep the same computation in the base and gradient passes.
    raw = []
    with net.value[2].register_forward_hook(lambda _, args, value: raw.append(value)):
        hidden = torch.zeros(len(batch.seat)//data.STEPS, 192)
        logits = net(*batch.inputs, hidden=hidden, compute_belief=False)[0]
    require(torch.equal(torch.isfinite(logits), batch.legal) and len(raw) == 1, 'Menu mismatch')
    return centered(logits, batch.legal), raw[0].gather(1, batch.seat[:, None]).flatten()


def errors(parts, b):
    actions, value = parts
    return torch.stack((actions.square().sum(1)/b.legal.sum(1), value.square()), dim=1)


def mean_seats(values, b):
    return torch.stack([values[b.active & (b.seat == s)].mean(0) for s in range(2)])


@torch.no_grad()
def target(spec, groups, seed):
    # Independent random network on the same player-visible inputs. Only the
    # fit half sets the per-seat scale. Validate on disjoint printed matchups.
    torch.manual_seed(seed)
    teacher = model.Policy(spec, **CONFIG)
    pred = [outputs(teacher, b) for b in groups]
    bases = torch.stack([mean_seats(v, b) for b, (_, v) in zip(groups[:FIT], pred)]).mean(0)
    delta = [(a, v-bases[b.seat]) for (a, v), b in zip(pred, groups)]
    scale = torch.stack([mean_seats(errors(d, b), b) for b, d in zip(groups[:FIT], delta)]).mean(0).sqrt()
    require(torch.isfinite(scale).all() and (scale > 0).all(), 'Degenerate target')
    return [(a*RMS/scale[b.seat, 0:1], v*RMS/scale[b.seat, 1]) for (a, v), b in zip(delta, groups)]


@torch.no_grad()
def start(net, groups):
    # Aggregate only voluntary observations and unpadded legal actions.
    layers = {f'block{i}': block.ff[2] for i, block in enumerate(net.blocks)}
    layers.update(readout=net.readout.ff[2], policy=net.policy[2], value=net.value[1])
    activities = {name: [] for name in layers}
    base = []
    for b in groups:
        def capture(name):
            def observe(_, args, x):
                mask = b.active
                if name in ('readout', 'policy'):
                    mask = mask[:, None] & b.legal
                activities[name].append(x[mask].abs().reshape(-1, x.size(-1)).double().sum(0))
            return observe
        with ExitStack() as hooks:
            for name, layer in layers.items():
                hooks.enter_context(layer.register_forward_hook(capture(name)))
            base.append(outputs(net, b))
    counts = {}
    for k, values in activities.items():
        x = torch.stack(values).sum(0)
        require(len(values) == len(groups) and x.mean() > 0, 'Missing activation')
        counts[k] = [int((x <= t*x.mean()).sum()) for t in (.01, .1)]
    return base, counts


def trial(net, groups, change, lr, order, *, passes=2):
    before, counts = start(net, groups)
    opt = torch.optim.AdamW(net.parameters(), lr=lr, weight_decay=0.)

    def objective(i):
        b = groups[i]
        pred = outputs(net, b)
        residual = tuple(out-old-d for out, old, d in zip(pred, before[i], change[i], strict=True))
        return mean_seats(errors(residual, b), b)

    @torch.no_grad()
    def score():
        e = torch.stack([objective(i) for i in range(len(groups))])
        require(e.isfinite().all(), 'Nonfinite loss')
        return torch.stack([e[:FIT].mean(0), e[FIT:].mean(0)])

    initial = score()
    require(torch.allclose(initial[0], torch.full_like(initial[0], RMS**2), atol=1e-6)
            and (initial[1] > 0).all(), 'Changed initial probe difficulty')
    for perm in order[:passes]:
        for i in perm:
            opt.zero_grad(set_to_none=True)
            objective(i).mean().backward()
            torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=True)
            opt.step()
    return dict(dormant=counts, initial=initial.tolist(), ratio=(score()/initial).tolist())


def main(seed, lr):
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    spec = policy('a0').spec
    groups = batches(spec)
    change = target(spec, groups, seed)
    rng = np.random.default_rng(seed)
    order = [rng.permutation(FIT).tolist() for _ in range(2)]
    for key in (*SOURCES, 'fresh'):
        clock = perf_counter()
        torch.manual_seed(7440)
        net = model.Policy(spec, **CONFIG) if key == 'fresh' else policy(key, spec)
        result = trial(net, groups, change, lr, order)
        print(json.dumps(dict(seed=seed, lr=lr, key=key, openings=OPENINGS,
                              elapsed=perf_counter()-clock, **result), allow_nan=False), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--seed', required=True, type=int)
    p.add_argument('--lr', type=float, default=.00003)
    args = p.parse_args()
    main(args.seed, args.lr)
