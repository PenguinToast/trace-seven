"""E503. Fuse the two board lookups and additions in the E470 PPO learner.

Apply inject() to the pinned model source. Enable use(net) around a single
ordered learner pass. Actor calls, menus and dense fallback stay unchanged.
Run python -B bench/neural/gather_sum.py for the CPU reference or add --cuda
for an explicit test of the compiled kernel on the frozen worker image.
"""
import argparse
from contextlib import contextmanager
from contextvars import ContextVar
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import re
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
MODEL = '60f628a2c4d560bf8e889cc70c0f9ad451c465c2034b1394d9418f2f002457fb'


def inject(data):
    original = '            return self.input_norm(designs(rows) + self.zone(rows[:, :, 1]) + self.piece(fields.float().asinh()))'
    if sha256(data).hexdigest() != MODEL or data.count(original.encode()) != 1:
        raise ValueError('Expected the original E470 model')
    branch = """            fused = getattr(self, '_gather_sum', None)
            if fused and spread and getattr(self, '_catalogue_bags', None):
                return self.input_norm(fused(designs, rows, self.piece(fields.float().asinh())))
"""
    result = data.replace(original.encode(), (branch + original).encode())
    compile(result, 'model.py', 'exec')
    return result


@lru_cache(maxsize=1)
def _kernel():
    global tl
    import triton
    import triton.language as tl

    @triton.jit
    def combine(TABLE, ID, ZONES, ZONE, PIECE, OUT, VALID, count):
        slot = tl.program_id(0)
        card = tl.load(ID + slot)
        zone = tl.load(ZONE + slot)
        valid = (card >= 0) & (card < count) & (zone >= 0) & (zone < 32)
        # The ordinary gathers check both indices, even on padding. Never
        # dereference an invalid address while the device check is pending.
        tl.store(VALID + slot, valid.to(tl.int32))
        i = tl.where(valid, card, 0).to(tl.int32)
        j = tl.where(valid, zone, 0)
        for start in tl.static_range(0, 192, 64):
            col = start + tl.arange(0, 64)
            x = tl.load(TABLE + 192*i + col)
            y = tl.load(ZONES + 192*j + col)
            z = tl.load(PIECE + 192*slot + col).to(tl.float32)
            tl.store(OUT + 192*slot + col, (x + y) + z)

    return combine


@lru_cache(maxsize=4)
def _launcher(device, bf16):
    # Same image and direct CUDA launcher as link_reduce. No host compiler.
    import torch
    from torch.cuda._utils import _cuda_load_module
    import triton
    from triton.backends.compiler import GPUTarget
    from triton.compiler import ASTSource

    if triton.__version__ != '3.5.1' or torch.__version__.split('+')[0] != '2.9.1':
        raise RuntimeError('Unverified gather CUDA launcher versions')
    major, minor = torch.cuda.get_device_capability(device)
    fn = _kernel()
    types = ['*fp32', '*i64', '*fp32', '*i32', '*bf16' if bf16 else '*fp32', '*fp32', '*i32', 'i32']
    source = ASTSource(fn, signature=dict(zip(fn.arg_names, types, strict=True)))
    binary = triton.compile(source, target=GPUTarget('cuda', 10*major+minor, 32), options=dict(num_warps=1))
    meta = binary.metadata
    params = binary.asm['ptx'].split('.entry ' + meta.name + '(', 1)[1].split(')', 1)[0]
    if (re.findall(r'\.param\s+\.(\w+)', params) != ['u64']*7 + ['u32'] + ['u64']*2
            or meta.num_warps != 1 or meta.num_ctas != 1 or meta.shared
            or meta.global_scratch_size or meta.profile_scratch_size):
        raise RuntimeError('Unexpected gather kernel parameter or scratch layout')
    return _cuda_load_module(binary.asm['cubin'], [meta.name])[meta.name]


def _cuda(table, index, weight, zone, projected):
    import torch
    with torch.cuda.device(table.device):
        launch = _launcher(table.device, projected.dtype == torch.bfloat16)
        out = torch.empty(projected.shape, device=table.device, dtype=torch.float32)
        valid = torch.empty(index.numel(), device=table.device, dtype=torch.int32)
        args = [table, index.contiguous(), weight, zone.contiguous(), projected, out, valid]
        launch(grid=(index.numel(), 1, 1), block=(32, 1, 1), args=[*args, len(table), out, out])
        torch._assert_async(valid.all(), 'Invalid board catalogue or zone index')
        return out


@lru_cache(maxsize=1)
def _operator():
    import torch
    from torch.nn import functional as F
    import catalogue_bags

    class Sum(torch.autograd.Function):
        @staticmethod
        def forward(ctx, table, index, weight, zone, projected, counts, bags):
            ctx.save_for_backward(index, zone)
            ctx.size, ctx.dtype = len(table), projected.dtype
            ctx.counts, ctx.bags = counts, bags
            if table.is_cuda:
                return _cuda(table, index, weight, zone, projected)
            cards = table.index_select(0, index.reshape(-1)).view_as(projected)
            return (cards + F.embedding(zone, weight, padding_idx=0)) + projected

        @staticmethod
        def backward(ctx, grad):
            index, zone = ctx.saved_tensors
            # Keep both original reductions. Reducing by (card, zone) first
            # would change the association. Index zero can be a real card
            # feature even though zone zero suppresses its embedding gradient.
            order, offsets = catalogue_bags.layout(index, ctx.size)
            with torch.autocast(grad.device.type, enabled=False):
                cards = F.embedding_bag(order, grad.flatten(0, 1), offsets,
                                        mode='sum', include_last_offset=True)
                zones = torch.ops.aten.embedding_backward.default(grad, zone, 32, 0, False, False)
            if ctx.counts is not None:
                ctx.counts['backward'] += 1
            if ctx.bags is not None:
                ctx.bags['backward'] += 1
            return cards, None, zones, None, grad.to(ctx.dtype), None, None

    return Sum


def summed(table, index, weight, zone, projected, counts=None, bags=None):
    """E470 ordered path only. The caller retains all original dummy indices."""
    import torch
    if (table.ndim != 2 or table.size(1) != 192 or not 0 < len(table) < 8192
            or weight.shape != (32, 192) or table.dtype != torch.float32 or weight.dtype != torch.float32
            or table.device.type not in ('cpu', 'cuda') or index.ndim != 2 or index.dtype != torch.long
            or not 0 < len(index) <= 1024 or not 0 < index.size(1) <= 256
            or zone.shape != index.shape or zone.dtype != torch.int32
            or projected.shape != (*index.shape, 192) or projected.dtype not in (torch.bfloat16, torch.float32)
            or any(t.device != table.device or t.is_neg() for t in (table, index, zone, weight, projected))
            or any(not t.is_contiguous() for t in (table, weight, projected))):
        raise ValueError('Expected bounded E470 boards and contiguous width-192 projections')
    out = _operator().apply(table, index, weight, zone, projected, counts, bags)
    if counts is not None:
        counts['forward'] += 1
        counts['board'] += index.numel()
        counts[table.device.type] += 1
    return out


@contextmanager
def use(net):
    """Replace only the board call inside E428's paired catalogue reader."""
    import catalogue_bags
    if (not net.linked or net.width != 192 or net._index_mode != 'padding' or net._pack_moves
            or net.zone.padding_idx != 0 or net.zone.max_norm is not None
            or net.zone.sparse or net.zone.scale_grad_by_freq or hasattr(net, '_gather_sum')):
        raise ValueError('Expected ordinary E470 board embeddings')
    coverage = dict(forward=0, backward=0, board=0, cpu=0, cuda=0)
    original = catalogue_bags.lookup
    # Let designs() handle the exact padding sentinels, range checks and
    # catalogue counters. Activate fusion only for this one synchronous call.
    pending = ContextVar('gather_sum', default=None)

    def read(designs, rows, projected):
        if rows.size(-1) != 32 or pending.get() is not None:
            raise ValueError('Unexpected board read')
        token = pending.set((rows[:, :, 1], projected))
        try:
            result = designs(rows)
            if pending.get() is not None:
                raise ValueError('Missing ordered catalogue lookup')
            return result
        finally:
            pending.reset(token)

    def lookup(table, index, counts=None):
        if pending.get() is None:
            return original(table, index, counts)
        zone, projected = pending.get()
        pending.set(None)
        return summed(table, index, net.zone.weight, zone, projected, coverage, counts)

    with patch.object(net, '_gather_sum', read, create=True), patch.object(catalogue_bags, 'lookup', lookup):
        yield coverage
        if coverage['forward'] != coverage['backward'] or coverage['cpu'] + coverage['cuda'] != coverage['forward']:
            raise ValueError('Incomplete board gradient coverage')


def prove(device):
    """Compare ordered FP32 catalogue, zone and projected-feature gradients."""
    import torch
    from torch.nn import functional as F
    import catalogue_bags
    device = torch.device(device)
    if device.type not in ('cpu', 'cuda'):
        raise ValueError('Expected cpu or cuda')
    generator = torch.Generator().manual_seed(503)
    counts = dict(forward=0, backward=0, board=0, cpu=0, cuda=0)
    for dtype in (torch.float32, torch.bfloat16):
        for n, b in ((3, 1), (5, 113), (32, 256)):
            def sample(*shape):
                return torch.randn(*shape, generator=generator, device='cpu').to(device)

            # Preserve real row strides, dummy IDs, a hidden design and
            # repeated addresses. Padding has its own deliberately nonzero row.
            columns = torch.randint(0, 32, (n, 48 + b*32 + 36), generator=generator, dtype=torch.int32)
            zone = columns.to(device)[:, 49:48+b*32:32]
            index = torch.randint(0, 614, (n, b), generator=generator).to(device)
            index[:, 0] = 0
            zone[:, 0] = 1
            zone[-1, -1] = 0
            index = torch.where(zone == 0, 614 + torch.arange(n, device=device)[:, None], index)
            table, weight = sample(742, 192), sample(32, 192)
            projected = sample(n, b, 192).to(dtype)
            # Reassociating the sum loses the unit in the final term.
            table[0, 0], weight[1, 0], projected[0, 0, 0] = 2.**32, -(2.**32), 1
            inputs = tuple(t.requires_grad_() for t in (table, weight, projected))
            reference = (catalogue_bags.lookup(table, index) + F.embedding(zone, weight, padding_idx=0)) + projected
            actual = summed(table, index, weight, zone, projected, counts)
            incoming = sample(n, b, 192, 2)[..., 0]
            want = torch.autograd.grad(reference, inputs, incoming)
            got = torch.autograd.grad(actual, inputs, incoming)
            for left, right in zip((reference, *want), (actual, *got), strict=True):
                if (left.shape != right.shape or left.dtype != right.dtype or
                        not torch.equal(left.contiguous().view(torch.uint8), right.contiguous().view(torch.uint8))):
                    raise ValueError('Changed board sum or derivative')
    if counts['forward'] != 6 or counts['backward'] != 6 or counts[device.type] != 6:
        raise ValueError('Incomplete board preflight')
    return dict(device=device.type, exact=True, cases=6, board=counts['board'], fp32=3, bf16=3)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cuda', action='store_true')
    args = parser.parse_args()
    import torch
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    print(json.dumps(prove('cuda' if args.cuda else 'cpu')))
