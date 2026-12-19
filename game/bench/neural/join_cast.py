"""Isolated E428 PPO input experiment. No patches, training or checkpoint loads.

From game/ with Torch, run
python -IB bench/neural/join_cast.py .neural/cloud-ordered-curve-e428/inputs.tar.gz
for a CPU comparison with the two frozen board reads. CUDA is explicit only.
"""
import argparse
import ast
from functools import lru_cache
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import tarfile

if __name__ == '__main__':
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')

import torch
from torch import nn
from torch.nn import functional as F


MODEL = '60f628a2c4d560bf8e889cc70c0f9ad451c465c2034b1394d9418f2f002457fb'
MEMBER = '.neural/bounded-ab-source/bench/neural/model.py'
WIDTH = 192


def frozen_block(path):
    """Read only the SHA-pinned E428 Block class from the original package."""
    with tarfile.open(path, 'r|gz') as archive:
        for item in archive:
            if item.name == MEMBER:
                if not item.isfile() or item.size > 1 << 20:
                    raise ValueError('Invalid model member')
                data = archive.extractfile(item).read()
                break
        else:
            raise ValueError('Missing E428 model')
    if sha256(data).hexdigest() != MODEL:
        raise ValueError('Changed E428 model')
    tree = ast.parse(data)
    block, = (node for node in tree.body if isinstance(node, ast.ClassDef) and node.name == 'Block')
    scope = dict(torch=torch, nn=nn, F=F)
    exec(compile(ast.Module(body=[block], type_ignores=[]), MEMBER, 'exec'), scope)
    return scope['Block']


@lru_cache(maxsize=1)
def _kernel():
    global tl
    import triton
    import triton.language as tl

    @triton.jit
    def merge(A, B, PREV, LAST, OUT, slots):
        slot = tl.program_id(0)
        row = tl.program_id(1)
        col = tl.arange(0, 256)
        ptr = ((row * slots + slot) * 192) + col
        a = tl.load(A + ptr, mask=col < 192, other=0.).to(tl.float32)
        b = tl.load(B + ptr, mask=col < 192, other=0.).to(tl.float32)
        value = b + a
        if tl.load(LAST + row) == slot + 1:
            value += tl.load(PREV + row * 192 + col, mask=col < 192, other=0.).to(tl.float32)
        tl.store(OUT + ptr, value, mask=col < 192)

    return merge


@lru_cache(maxsize=4)
def _launcher(device):
    # As in link_reduce, the pinned image has no host compiler.
    from torch.cuda._utils import _cuda_load_module
    import triton
    from triton.backends.compiler import GPUTarget
    from triton.compiler import ASTSource

    if triton.__version__ != '3.5.1' or torch.__version__.split('+')[0] != '2.9.1':
        raise RuntimeError('Unverified CUDA launcher versions')
    major, minor = torch.cuda.get_device_capability(device)
    fn = _kernel()
    types = ['*bf16'] * 3 + ['*i64', '*fp32', 'i32']
    ast_src = ASTSource(fn, signature=dict(zip(fn.arg_names, types, strict=True)))
    binary = triton.compile(ast_src, target=GPUTarget('cuda', 10*major+minor, 32), options=dict(num_warps=1))
    meta = binary.metadata
    params = binary.asm['ptx'].split('.entry ' + meta.name + '(', 1)[1].split(')', 1)[0]
    if (re.findall(r'\.param\s+\.(\w+)', params) != ['u64']*5 + ['u32'] + ['u64']*2
            or meta.num_warps != 1 or meta.num_ctas != 1 or meta.shared
            or meta.global_scratch_size or meta.profile_scratch_size):
        raise RuntimeError('Unexpected merge kernel launch layout')
    return _cuda_load_module(binary.asm['cubin'], [meta.name])[meta.name]


def _combine(first, second, previous, last):
    n, slots, _ = first.shape
    if first.is_cuda:
        with torch.cuda.device(first.device):
            launch = _launcher(first.device)
            out = torch.empty(first.shape, device=first.device, dtype=torch.float32)
            args = [t.contiguous() for t in (first, second, previous, last)]
            launch(grid=(slots, n, 1), block=(32, 1, 1), args=[*args, out, slots, out, out])
        return out
    # Preserve separate widening before accumulation. A single shared
    # autocast edge would add the two derivatives in BF16 instead.
    grad = second.float() + first.float()
    rows, = torch.where(last > 0)
    grad[rows, last[rows] - 1] += previous[rows, 0].float()
    return grad


class _Join(torch.autograd.Function):
    @staticmethod
    def forward(ctx, pieces, moves, prior):
        n, b, w = pieces.shape
        # E354 local one-based prior encoding. Null maps to 0. Any two
        # marked rows overflow the board, so gather rejects them even
        # when a subsequent menu slot would be a valid joined address.
        code = (prior * torch.arange(b, 2*b, device=pieces.device)).sum(1)
        last = (code - (b - 1)).clamp_min_(0)
        index = (last - 1).clamp_min_(0)[:, None, None].expand(-1, 1, w)
        previous = pieces.gather(1, index).masked_fill_(last[:, None, None] == 0, 0)
        ctx.save_for_backward(last)
        ctx.board = b
        joined = torch.empty((n, b + moves.size(1), w), dtype=torch.bfloat16, device=pieces.device)
        joined[:, :b].copy_(pieces)
        joined[:, b:].copy_(moves)
        # Distinct views are essential for separate backward edges.
        return previous.bfloat16(), joined, joined.view_as(joined)

    @staticmethod
    @torch.autograd.function.once_differentiable
    def backward(ctx, previous, first, second):
        last, = ctx.saved_tensors
        grad = _combine(first, second, previous, last)
        return grad[:, :ctx.board], grad[:, ctx.board:], None


def dense(pieces, moves, prior):
    """Reference E428 graph. Each block's Linear performs its own cast."""
    previous = prior[:, None].float() @ pieces
    source = torch.cat((pieces, moves), 1)
    return previous, source, source


def joined(pieces, moves, prior):
    """Return the prior and the individual sources for blocks 0 and 2.

    This primitive only applies to ordinary dense PPO with one or zero
    prior markers per board. Ordered menu gradients still join separately.
    """
    if (pieces.ndim != 3 or moves.ndim != 3 or min(pieces.shape) < 1 or moves.size(1) < 1
            or pieces.shape[::2] != moves.shape[::2] or prior.shape != pieces.shape[:2]
            or pieces.dtype != torch.float32 or moves.dtype != torch.float32 or prior.dtype != torch.bool
            or moves.device != pieces.device or prior.device != pieces.device):
        raise ValueError('Expected aligned FP32 board and moves with a Boolean prior matrix')
    device = pieces.device.type
    if (device not in ('cpu', 'cuda') or not torch.is_autocast_enabled(device)
            or torch.get_autocast_dtype(device) != torch.bfloat16 or pieces.size(2) != WIDTH
            or len(pieces) > 1024 or max(pieces.size(1), moves.size(1)) > 256):
        return dense(pieces, moves, prior)
    return _Join.apply(pieces, moves, prior)


def check(block, device, n, board, menu, amp):
    """Synthetic frozen-shape forward and VJP through three actual blocks."""
    layers = nn.ModuleList(block(WIDTH) for _ in range(3)).to(device)
    x, pieces, moves = [torch.randn(n, slots, WIDTH, device=device, requires_grad=True)
                        for slots in (8, board, menu)]
    prior = torch.zeros(n, board, dtype=torch.bool, device=device)
    prior[1::3, 0] = True
    prior[2::3, -1] = True
    valid = torch.rand(n, board + menu, device=device) > 0.3
    valid[:, 0] = True
    weights = torch.randn_like(x)
    params = (x, pieces, moves, *layers.parameters())

    def run(read):
        with torch.autocast(device, dtype=torch.bfloat16, enabled=amp):
            previous, left, right = read(pieces, moves, prior)
            z = layers[0](x + previous, left, valid)
            z = layers[2](layers[1](z), right, valid)
        if amp and read is joined and left.dtype != torch.bfloat16:
            raise RuntimeError('Unexpected dense fallback')
        return (previous, z, *torch.autograd.grad(z, params, weights))

    reference, actual = run(dense), run(joined)
    for a, b in zip(reference, actual, strict=True):
        torch.testing.assert_close(a, b, rtol=0, atol=0)
    return dict(shape=[n, board, menu], bf16=amp, outputs=2, gradients=len(params), exact=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('package', type=Path)
    parser.add_argument('--cuda', action='store_true')
    args = parser.parse_args()
    torch.set_num_threads(1)
    torch.manual_seed(471)
    torch.use_deterministic_algorithms(True)
    frozen = frozen_block(args.package)
    for shape in ((3, 1, 1), (7, 112, 20), (5, 185, 251)):
        for bf16 in (False, True):
            print(json.dumps(check(frozen, 'cuda' if args.cuda else 'cpu', *shape, bf16)), flush=True)
