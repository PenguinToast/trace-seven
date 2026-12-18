"""Disposable CPU proof for a joint print/zone read in dense v2 PPO.

From game/: python -B bench/neural/zone_catalogue.py .neural/native-c2/scratch/0000.json
    --exe .neural/progress-e112b.exe
Use 0001.json for restored AdamW moments. Check the entire archived transcript,
then teacher-force the first few games through both seats with recomputed FP32
behavior. These small optimizer checks are neither training nor an attempt to
reproduce the original BF16 trajectory. Never write a model.

The forward computes the same FP32 sums, once per possible pair, including
the 128 detached design sentinels. The backward uses the original two
reductions on the original row order. Reducing by pair first would change
floating-point association. No pair table survives the optimizer step.
"""
import argparse
from collections import Counter
from contextlib import contextmanager
from copy import deepcopy
import json
import os
from pathlib import Path
from statistics import median
import sys
from time import perf_counter
from types import MethodType
from unittest.mock import patch

if __name__ == '__main__':
    os.environ.update(CUDA_VISIBLE_DEVICES='-1', TRACE7_POLICY_THREADS='1',
                      OMP_NUM_THREADS='1', MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1')

import numpy as np
import torch
from torch.nn import functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalogue_backward import _mark, _raw_step
from learning import Sequence, batches, credit, update
from model import batch_rows, load
from native_replay import replay
from ppo_bench import state_digest
from resident import Resident


class Joint(torch.autograd.Function):
    @staticmethod
    def forward(ctx, cards, ids, weight, zone):
        if (ids.shape != zone.shape or cards.dtype != torch.float32 or weight.dtype != torch.float32
                or cards.size(1) != weight.size(1) or ids.dtype != torch.long):
            raise ValueError('Expected padded FP32 catalogue and aligned zone IDs')
        ctx.save_for_backward(ids, zone)
        ctx.size, ctx.zones = cards.shape, len(weight)
        pairs = (cards[:, None] + weight[None]).flatten(0, 1)
        address = ids * len(weight) + zone
        # An invalid zone must never silently alias the previous/next card.
        address.masked_fill_((zone < 0) | (zone >= len(weight)), len(pairs))
        return pairs.index_select(0, address.flatten()).view(*ids.shape, -1)

    @staticmethod
    def backward(ctx, grad):
        ids, zone = ctx.saved_tensors
        cards = grad.new_zeros(ctx.size)
        cards.index_put_((ids,), grad, accumulate=True)
        weight = torch.ops.aten.embedding_backward.default(grad, zone, ctx.zones, 0, False, False)
        return cards, None, weight, None


@contextmanager
def routed(net):
    """For a benchmark clone. Defer only the first of the two catalogue reads."""
    if (not net.linked or net._index_mode != 'padding' or net._pack_moves
            or net.zone.padding_idx != 0 or net.zone.max_norm is not None
            or net.zone.sparse or net.zone.scale_grad_by_freq):
        raise ValueError('Expected ordinary v2 catalogue padding')
    stats = Counter()

    class Board:
        def __init__(self, cards, ids):
            self.cards, self.ids = cards, ids

        def __add__(self, other):
            weight, zones = other
            stats.update(calls=1, rows=self.ids.numel(), pairs=len(weight)*len(self.cards))
            return Joint.apply(self.cards, self.ids, weight, zones)

    def zone(module, ids):
        if module.training and torch.is_grad_enabled():
            return module.weight, ids
        return torch.nn.Embedding.forward(module, ids)

    def read(cards, ids):
        stats.update(reads=1)
        return Board(cards, ids) if stats['reads'] % 2 else cards[ids]

    with patch.object(net.zone, 'forward', MethodType(zone, net.zone)), \
            net.text.register_forward_hook(_mark(net.design.num_embeddings, read)):
        yield stats
    if not stats['calls'] or stats['reads'] != 2 * stats['calls']:
        raise ValueError('Incomplete board/action coverage')


def traffic(rows, pairs, width):
    """Logical FP32 accesses only. No assumptions on caches or physical bandwidth.

    Dense: two source reads, two writes, two reads, one write. Joint:
    table build (two reads and one write), lookup (one read and one write).
    Excludes narrow indices, sentinel fill, all backward work and allocations.
    """
    return dict(dense_adds=rows*width, joint_adds=pairs*width,
                dense_bytes=7*rows*width*4, joint_bytes=(3*pairs+2*rows)*width*4,
                avoided_intermediate_bytes=(2*rows-pairs)*width*4)


def transcript(path, exe, games):
    spec = json.loads(path.read_bytes())
    if (spec['mode'] != 'policy' or not 0 < games <= spec['games']
            or not all(spec.get(k) is True for k in ('forced_passes', 'live_ice', 'subroutines',
                                                       'captions', 'run_history'))
            or any(spec.get(k) for k in ('corp_text', 'access_links', 'current_links'))):
        raise ValueError('Expected a compact 6-pass archive')
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    audit = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    selected, sizes = {}, {}
    taken = Counter()

    def observe(batch):
        for item in batch:
            i, side = item['i'], item['side']
            row = np.frombuffer(item['row'], dtype='<i2')
            sizes.setdefault((i, side), []).append((int(row[0]), int(row[1])))
            if i < games:
                row = row.copy()
                row[2] = choices[i][taken[i]]
                taken[i] += 1
                selected.setdefault((i, side), []).append(row)

    proof = replay(path, exe, observe=observe)
    if (proof['complete'] != proof['games'] or len(sizes) != 2*proof['games']
            or any(taken[i] != len(choices[i]) for i in range(games))):
        raise ValueError('Expected all accepted moves and both seats')
    seats = [Sequence(selected[i, side], 1 if side == audit[i]['winner'] else -1)
             for i, side in sorted(selected)]
    return proof, seats, [Sequence(sizes[k], 0) for k in sorted(sizes)]


@torch.no_grad()
def behavior(net, sequences):
    net.eval()
    for seq in sequences:
        start = torch.zeros(1, net.width)
        states = [start]
        with net.history.register_forward_hook(lambda m, x, out: states.append(out[0][0, :-1])):
            logits, value, *_ = net(*batch_rows(seq.rows, 'cpu', net.spec), start, compute_belief=False)
        choices = torch.tensor([int(r[2]) for r in seq.rows])
        selected = logits.log_softmax(1)[torch.arange(len(choices)), choices]
        seq.behavior = list(zip(selected.tolist(), value.tolist(), torch.cat(states).numpy(), strict=True))
        credit(seq, .95, 1.)
    net.train()


def schedule(sequences):
    rng = np.random.default_rng(17)
    for _ in range(2):
        yield from batches(sequences, 16, 1024, rng, bucket=True)


def step(net, opt, cache, blocks):
    output = []
    with net.register_forward_hook(lambda m, x, y: output.extend(t.detach() for t in y if t is not None)):
        metrics, gradients = _raw_step(net, lambda: update(net, opt, blocks, cache.length, True, False,
                                                  bonus=.003, kl_penalty=.2, beliefs=False, resident=cache))
    return output, metrics, gradients, [p.grad for p in net.parameters()], net.state_dict(), opt.state_dict()


@torch.no_grad()
def micro(net, cache, blocks, repeats):
    """Time just the two lookups plus add vs table construction plus read."""
    (_, board, _), *_ = cache.gather(blocks, cache.length, False)
    cards = net.design.weight + net.text(net.prints) * 8.
    dummy = torch.arange(len(board))[:, None] % 128 + len(cards)
    table = torch.cat((cards, cards[:1].expand(128, -1)))
    zones = board[:, :, 1]
    ids = torch.where(zones == 0, dummy, board[:, :, 0])
    weight = net.zone.weight
    def dense():
        return table[ids] + F.embedding(zones, weight, padding_idx=0)
    def joint():
        return Joint.apply(table, ids, weight, zones)
    torch.testing.assert_close(dense(), joint(), rtol=0, atol=0)
    times = dict(dense=[], joint=[])
    for i in range(2*repeats):
        for func in ((dense, joint) if not i % 2 else (joint, dense)):
            start = perf_counter()
            out = func()
            times[func.__name__].append(perf_counter() - start)
            del out
    return dict(rows=ids.numel(), repeats=2*repeats, median_s={k:median(v) for k,v in times.items()})


def measure(path, exe, checkpoint, games, repeats):
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    spec = torch.load(checkpoint, weights_only=True, map_location='cpu', mmap=True)['schema']
    net, state = load(checkpoint, spec, 'cpu')
    if spec.get('profile') != 'manual-compact-6-pass' or state['metadata'].get('teacher_free') is not True:
        raise ValueError('Expected an independent Scratch checkpoint')
    net.configure_indexing('padding')
    opt = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=True)
    restored = state.get('optimizer') is not None
    if restored:
        opt.load_state_dict(state['optimizer'])
    proof, sequences, sizes = transcript(path, exe, games)
    totals = Counter()
    table = (net.design.num_embeddings+128) * net.zone.num_embeddings
    for group in schedule(sizes):
        width = max(row[0] for s,i in group for row in s.rows[i:i+16])
        totals.update(rows=width*len(group)*16, calls=1, pairs=table)
    behavior(net, sequences)
    cache = Resident(sequences, spec, 16, 'cpu', beliefs=False)
    groups = list(schedule(sequences))
    trial, other = deepcopy((net, opt))
    sample = micro(net, cache, groups[0], repeats)
    with routed(trial) as stats:
        for group in groups:
            old = step(net, opt, cache, group)
            new = step(trial, other, cache, group)
            torch.testing.assert_close(new, old, rtol=0, atol=0)
            del old, new
    digest = state_digest(net, opt)
    if stats['calls'] != len(groups) or digest != state_digest(trial, other):
        raise ValueError('Incomplete update or changed optimizer state')
    return dict(replay=proof, full_schedule=totals,
                fp32=traffic(totals['rows'], totals['pairs'], net.width),
                tested_games=games, restored_adamw=restored, selected_rows=sum(len(s.rows) for s in sequences),
                exact_updates=stats['calls'], tested_layout=stats, state_sha256=digest, micro=sample)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('file', type=Path)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--games', type=int, default=2)
    p.add_argument('--repeats', type=int, default=3)
    args = p.parse_args()
    if args.file.stem not in ('0000', '0001') or not 0 < args.games <= 8 or args.repeats < 1:
        p.error('Expected 0000 or 0001, one to eight CPU proof games and positive repeats')
    run = args.file.parent
    checkpoint = run.with_suffix('.pt') if args.file.stem == '0000' else run/'0000.pt'
    print(json.dumps(measure(args.file, args.exe, checkpoint, args.games, args.repeats), allow_nan=False))
