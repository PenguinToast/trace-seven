"""Offline E428 send/receive microbenchmark. Use real link layouts with
synthetic 192-wide states, upstream gradients and weights. No PPO or model I/O.

From game/ with Torch:
python -IB bench/neural/sparse_projection.py .neural/replay-e453c/a0-0000.json \
  --exe .neural/triage-e453/build-wire/release/trace7-sim.exe
Repeat with b1-0000.json or b0-0013.json (the round-wide fallback).
Each sample checks an untimed pair before alternating timed pairs. Report
numerical drift even when small. Only exact=true includes bitwise agreement.
"""
import argparse
from collections import defaultdict
from hashlib import sha256
import json
import os
from pathlib import Path
from statistics import median
import sys
from time import perf_counter

if __name__ == '__main__':
    os.environ.update(TRACE7_POLICY_THREADS='1', OMP_NUM_THREADS='1', MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1')

import numpy as np
import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
from learning import Sequence, batches
import link_reduce
from model import Policy
from native_replay import replay
import ordered_learner

# E453 generation 3. Also bind the preceding shuffle state for the restored round.
PINS = {
    'a0-0000': 'b4d63b52b2c87fb0cef1fbd5f2b90e526c8b5c174d10612d88edb3cf668ed3f5',
    'b1-0000': 'ae1c613c73b827b3699bb6c0f53b6e3d7854b0dbf21927809bb98c5a1d645f1e',
    'b0-0012': '2c9f2a741c43de2bbafd202d86d436ba867dca65070b59dcba7708b4080d6ba6',
    'b0-0013': 'fc281baac67b180cf65746550d3df34fd8d2fa1158be49f74a69861adcdbe84c',
}


def marker(path):
    data = path.with_suffix('.ready.json').read_bytes()
    if sha256(data).hexdigest() != PINS[path.stem]:
        raise ValueError('Changed training receipt')
    return json.loads(data)


def layouts(path, exe):
    """Reproduce both PPO passes before choosing the first, middle and last batches."""
    if path.stem not in PINS or path.stem == 'b0-0012' or path.suffix != '.json':
        raise ValueError('Expected a pinned E453 layout')
    record = marker(path)
    for suffix in ('.json', '.choices.json', '.audit.json'):
        if sha256(path.with_suffix(suffix).read_bytes()).hexdigest() != record['files'][suffix]:
            raise ValueError('Changed archived evidence')
    coverage = ordered_learner.verify(record['log'])
    args = record['identity']['args']
    rng = np.random.default_rng(int(args[args.index('--seed')+1]))
    if path.stem == 'b0-0013':
        rng.bit_generator.state = marker(path.with_name('b0-0012.json'))['shuffle']
    seats = defaultdict(list)

    def observe(batch):
        for item in batch:
            data = np.frombuffer(item['row'], dtype='<i2')
            b, a = map(int, data[:2])
            links = data[52:52+32*b].reshape(b, 32)[:, 20:22].copy()
            seats[item['i'], item['side']].append((b, a, links))

    audit = replay(path, exe, observe=observe)
    if audit['complete'] != 432 or len(seats) != 864 or audit['rows'] != coverage['observations']:
        raise ValueError('Failed accepted-game replay')
    sequences = [Sequence(seats[k], 1) for k in sorted(seats)]
    samples = []
    for epoch, counts in enumerate(coverage['passes']):
        total = dict(forward=0, backward=0, board=0, actions=0)
        for i, blocks in enumerate(batches(sequences, 16, 1024, rng, bucket=True)):
            rows = [s.rows[min(j, len(s.rows)-1)] for s, k in blocks for j in range(k, k+16)]
            width = max(r[0] for r in rows)
            total['board'] += len(rows)*width
            total['actions'] += len(rows)*max(r[1] for r in rows)
            total['forward'] += 1
            total['backward'] += 1
            if i in (0, counts['forward']//2, counts['forward']-1):
                links = np.zeros((len(rows), width, 2), dtype=np.int32)
                for j, (b, _, pointers) in enumerate(rows):
                    links[j, :b] = pointers
                samples.append((epoch, i, torch.from_numpy(links)))
        if total != counts:
            raise ValueError('Changed PPO batch order, padding or population')
    if rng.bit_generator.state != record['shuffle']:
        raise ValueError('Changed PPO shuffle state')
    return audit, coverage['fallback'], samples


class Occupied(nn.Module):
    """Compute rows once in source order. Restore local addresses before delivery."""
    def __init__(self, layer):
        super().__init__()
        self.layer = layer
        self.index = None

    def forward(self, x):
        if self.index is None:
            return self.layer(x)
        flat = x.flatten(0, 1)
        # Execute the empty projection too. AdamW must see zero gradients,
        # not missing gradients, even on a minibatch with no links.
        live = self.layer(flat.index_select(0, self.index))
        full = live.new_zeros(len(flat), live.size(-1))
        return full.index_copy_(0, self.index, live).view(*x.shape[:2], live.size(-1))


class Messages(nn.Module):
    _members = Policy._members

    def __init__(self):
        super().__init__()
        self.send = Occupied(nn.Sequential(nn.Linear(192, 48), nn.GELU()))
        # No bias. An untouched inbox always projects to zero.
        self.receive = Occupied(nn.Linear(48, 192, bias=False))
        self.local_norm = nn.LayerNorm(192)


def guard(links, fallback):
    """The real learner checks fan-in across the *whole* resident rollout."""
    if (links.ndim != 3 or links.shape[2] != 2 or links.dtype != torch.int32 or links.device.type != 'cpu'
            or not 0 < len(links) <= 1024 or not links.size(1)
            or (links < 0).any() or (links > links.size(1)).any()
            or fallback not in ('none', 'links', 'dense')):
        raise ValueError('Invalid local link or fallback')
    if fallback == 'none' and (links.size(1) > 256 or link_reduce._wide(links)):
        raise ValueError('Missing round fallback')


def selectors(links, device):
    """One row for each live sender and each recipient across both channels."""
    pointers = links.numpy()
    present = pointers != 0
    destinations = np.zeros(pointers.shape[:2], dtype=bool)
    rows, columns, channels = np.nonzero(present)
    destinations[rows, pointers[rows, columns, channels]-1] = True
    return tuple(torch.as_tensor(np.flatnonzero(mask), device=device, dtype=torch.long)
                 for mask in (present.any(axis=2), destinations))


def evaluate(net, pieces, upstream, board, links, *, fallback, sparse, bf16):
    device = pieces.device

    def now():
        if device.type == 'cuda':
            torch.cuda.synchronize(device)
        return perf_counter()

    # Reuse the exact E428 forward/backward and fallback. Only the two
    # projections change. Time CPU selectors and their uploads each trial.
    with ordered_learner._links(net, fallback) as counts:
        begin = now()
        if sparse and fallback == 'none':
            net.send.index, net.receive.index = selectors(links, device)
        else:
            net.send.index = net.receive.index = None
        with torch.autocast(device.type, dtype=torch.bfloat16, enabled=bf16):
            out = net._members(pieces, board)
        params = dict(net.named_parameters())
        grads = torch.autograd.grad(out, (pieces, *params.values()), upstream)
        elapsed = now() - begin
    if counts['forward'] != 1 or counts['backward'] != 1 or counts['board'] != links.shape[0]*links.shape[1]:
        raise ValueError('Missing delivery coverage')
    return elapsed, dict(output=out.detach(), input_grad=grads[0], **dict(zip(params, grads[1:], strict=True)))


def difference(before, after):
    if before.shape != after.shape or before.dtype != after.dtype:
        raise ValueError('Changed output shape or type')
    delta = after - before
    if not torch.isfinite(delta).all():
        raise ValueError('Nonfinite projection or gradient')
    exact = torch.equal(before.contiguous().view(torch.uint8), after.contiguous().view(torch.uint8))
    return dict(exact=exact, max_abs=delta.abs().max().item(),
                relative_l2=(torch.linalg.vector_norm(delta)/torch.linalg.vector_norm(before).clamp_min(1e-12)).item())


def bench(links, *, fallback='none', device='cpu', bf16=False, repeat=2, seed=453):
    guard(links, fallback)
    if repeat < 1:
        raise ValueError('Expected a positive repeat count')
    torch.manual_seed(seed)
    net = Messages().to(device)
    x = torch.randn(*links.shape[:2], 192, device=device, requires_grad=True)
    grad = torch.randn_like(x)
    board = torch.zeros(*links.shape[:2], 32, device=device, dtype=torch.int32)
    board[..., 20:22] = links

    def run(sparse):
        return evaluate(net, x, grad, board, links, fallback=fallback, sparse=sparse, bf16=bf16)

    _, reference = run(False)
    _, trial = run(True)
    checks = {k: difference(reference[k], trial[k]) for k in reference}
    del reference, trial
    if fallback != 'none' and not all(c['exact'] for c in checks.values()):
        raise ValueError('Fallback differs from dense')
    projected = [len(m.index) if m.index is not None else links.shape[0]*links.shape[1]
                 for m in (net.send, net.receive)]
    elapsed = [[], []]
    for j in range(repeat):
        for sparse in ((False, True) if j % 2 == 0 else (True, False)):
            elapsed[sparse].append(run(sparse)[0])
    return dict(precision='bf16' if bf16 else 'fp32', shape=list(links.shape[:2]), projected=projected,
                dense_s=median(elapsed[0]), sparse_s=median(elapsed[1]), checks=checks)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('workload', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--device', choices=['cpu', 'cuda'], default='cpu')
    parser.add_argument('--repeat', type=int, default=2)
    parser.add_argument('--precision', choices=['bf16', 'fp32', 'both'], default='both')
    args = parser.parse_args()
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.utils.deterministic.fill_uninitialized_memory = False
    audit, fallback, batches = layouts(args.workload, args.exe)
    print(json.dumps(dict(audit=audit, fallback=fallback, device=args.device, repeat=args.repeat)), flush=True)
    for epoch, i, links in batches:
        for precision in ('fp32', 'bf16'):
            if args.precision not in ('both', precision):
                continue
            values = bench(links, device=args.device, bf16=precision == 'bf16', repeat=args.repeat,
                           fallback=fallback, seed=453+epoch*1000+i)
            print(json.dumps(dict(epoch=epoch, batch=i, **values), allow_nan=False), flush=True)


if __name__ == '__main__':
    main()

