"""E354. Joint gradients for PPO in the isolated E352 board model.

Only CUDA uses the compiled kernel. TRITON_INTERPRET=1 exercises it with
small CPU tensors. Ordinary CPU tests use the E352 ordered adjoint. The
device ABI is specific to the frozen training image, as in E300.
"""
from contextlib import contextmanager
from functools import lru_cache
import os
import re
from unittest.mock import patch

import torch

import board_adjoint as reference


@lru_cache(maxsize=1)
def _kernel():
    global tl
    import triton
    import triton.language as tl

    @triton.jit
    def merge(S, T, LAST, GS, GT, GP, OUT, board, menu, width: tl.constexpr,
              columns: tl.constexpr, features: tl.constexpr):
        # One proposal per move channel and one more for the previous
        # decision. Only the first proposal for a physical slot writes it.
        k = tl.program_id(0)
        row = tl.program_id(1)
        start = row * menu
        loc = start + k % menu
        last = tl.load(LAST + row)
        slot = tl.where(k == 2 * menu, last,
                        tl.where(k < menu, tl.load(S + loc), tl.load(T + loc)))
        if (slot > 0) & (slot <= board):
            pos = tl.arange(0, columns)
            src = tl.load(S + start + pos, mask=pos < menu, other=0)
            dst = tl.load(T + start + pos, mask=pos < menu, other=0)
            si = tl.where(src == slot, pos, menu)
            ti = tl.where(dst == slot, pos, menu)
            i = tl.min(si, axis=0)
            j = tl.min(ti, axis=0)
            # With no menu occurrence, j + menu names the prior-only writer.
            if k == tl.where(i < menu, i, j + menu):
                f = tl.arange(0, features)
                addr = OUT + (row * board + slot - 1) * width + f
                value = tl.load(addr, mask=f < width, other=0.)
                if slot == last:
                    value += tl.load(GP + row * width + f, mask=f < width, other=0.)
                a = tl.full((features,), 0., tl.float32)
                b = tl.full((features,), 0., tl.float32)
                # Parallelize the integer searches. Each channel's additions
                # must stay in original order, including duplicate moves.
                while i < menu:
                    a += tl.load(GS + (start + i) * width + f, mask=f < width, other=0.)
                    i = tl.min(tl.where(si > i, si, menu), axis=0)
                while j < menu:
                    b += tl.load(GT + (start + j) * width + f, mask=f < width, other=0.)
                    j = tl.min(tl.where(ti > j, ti, menu), axis=0)
                tl.store(addr, value + (a + b), mask=f < width)

    return merge


@lru_cache(maxsize=64)
def _binary(capability, width, columns, features):
    import triton
    from triton.compiler import ASTSource
    from triton.backends.compiler import GPUTarget

    if triton.__version__ != '3.5.1' or torch.__version__.split('+')[0] != '2.9.1':
        raise RuntimeError('Unverified board kernel versions')
    fn = _kernel()
    types = ['*i64'] * 3 + ['*fp32'] * 4 + ['i32'] * 2 + ['constexpr'] * 3
    src = ASTSource(fn, signature=dict(zip(fn.arg_names, types, strict=True)),
                    constexprs=dict(width=width, columns=columns, features=features))
    compiled = triton.compile(src, target=GPUTarget('cuda', capability, 32), options=dict(num_warps=1))
    meta = compiled.metadata
    decl = compiled.asm['ptx'].split('.entry ' + meta.name + '(', 1)[1].split(')', 1)[0]
    if (re.findall(r'\.param\s+\.(\w+)', decl) != ['u64'] * 7 + ['u32'] * 2 + ['u64'] * 2
            or meta.num_warps != 1 or meta.num_ctas != 1 or meta.shared
            or meta.global_scratch_size or meta.profile_scratch_size):
        raise RuntimeError('Unexpected board kernel launch layout')
    return compiled.asm['cubin'], meta.name


@lru_cache(maxsize=64)
def _launcher(device, width, columns, features):
    from torch.cuda._utils import _cuda_load_module

    major, minor = torch.cuda.get_device_capability(device)
    cubin, name = _binary(10*major+minor, width, columns, features)
    return _cuda_load_module(cubin, [name])[name]


def _merge(source, target, last, first, second, previous, dense):
    import triton

    n, board, width = dense.shape
    menu = source.size(1)
    # dense may be a view of upstream storage. Do not modify it.
    out = dense.clone(memory_format=torch.contiguous_format)
    args = [t.contiguous() for t in (source, target, last, first, second, previous.float())]
    args.extend([out, board, menu])
    columns = triton.next_power_of_2(menu)
    features = triton.next_power_of_2(width)
    grid = (2 * menu + 1, n)
    if dense.is_cuda:
        with torch.cuda.device(dense.device):
            launch = _launcher(dense.device, width, columns, features)
            # Unused workspace and profile pointers in the checked PTX ABI.
            launch(grid=(*grid, 1), block=(32, 1, 1), args=[*args, out, out])
    else:
        _kernel()[grid](*args, width, columns, features, num_warps=1)
    return out


# On the pinned 4090 image, deterministic padded gather and an ordered
# scalar reduction disagree for 32 repeated reads of a single slot. A
# shape guard bounds the multiplicity in each channel without a host sync.
WIDE = 32


def _previous(pieces, prior):
    # A second prior overflows the local board and gather rejects it.
    b = pieces.size(1)
    code = (prior * torch.arange(b, 2*b, device=pieces.device)).sum(1)
    last = (code - (b - 1)).clamp_min_(0)
    previous = reference._read(pieces, last[:, None])
    if torch.is_autocast_enabled(pieces.device.type):
        previous = previous.to(torch.get_autocast_dtype(pieces.device.type))
    return last, previous


def _wide(pieces, source, target, prior, counts):
    # Use the original padded graph for both channels. A shared buffer is
    # required even when just one channel has many repeated destinations.
    padded = torch.nn.functional.pad(pieces, (0, 0, 1, 0))

    def read(index):
        return padded.gather(1, index[..., None].expand(-1, -1, pieces.size(2)))

    if counts is not None:
        def measured(grad):
            counts['backward'] += 1
        padded.register_hook(measured)
    first, second = read(source), read(target)
    return first, second, _previous(pieces, prior)[1], pieces


class _Joint(torch.autograd.Function):
    @staticmethod
    def forward(ctx, pieces, source, target, prior, counts):
        last, previous = _previous(pieces, prior)
        ctx.save_for_backward(source, target, last)
        ctx.counts = None
        ctx.counter = counts
        return reference._read(pieces, source), reference._read(pieces, target), previous, pieces

    @staticmethod
    def backward(ctx, first, second, previous, dense):
        if ctx.counter is not None:
            ctx.counter['backward'] += 1
        if not dense.is_cuda and os.environ.get('TRITON_INTERPRET') != '1':
            return reference._Board.backward(ctx, first, second, previous, dense)
        grad = _merge(*ctx.saved_tensors, first, second, previous, dense)
        return grad, None, None, None, None


def joint(pieces, source, target, prior, counts=None):
    if (pieces.device.type not in ('cpu', 'cuda') or pieces.dtype != torch.float32
            or pieces.ndim != 3 or min(pieces.shape) <= 0 or pieces.size(2) > 512 or len(pieces) > 65535
            or source.shape != target.shape or source.ndim != 2 or len(source) != len(pieces)
            or not 0 < source.size(1) <= 1024 or max(pieces.numel(), source.numel()*pieces.size(2)) >= 2**31
            or any(t.device != pieces.device or t.dtype != torch.long for t in (source, target))
            or prior.device != pieces.device or prior.shape != pieces.shape[:2] or prior.dtype != torch.bool):
        raise ValueError('Expected FP32 board and matching local pointers')
    if counts is not None:
        counts['forward'] += 1
        counts['board'] += pieces.size(0)*pieces.size(1)
        counts['actions'] += source.numel()
    if source.size(1) >= WIDE:
        return _wide(pieces, source, target, prior, counts)
    return _Joint.apply(pieces, source, target, prior, counts)


@contextmanager
def board_reads(net):
    if (not net.linked or net._index_mode != 'padding' or hasattr(net, '_board_adjoint')
            or hasattr(net, '_menu_pair')):
        raise ValueError('Expected E300 PPO with catalogue padding')
    counts = dict(forward=0, backward=0, board=0, actions=0)
    with patch.object(net, '_board_adjoint', lambda *a: joint(*a, counts=counts), create=True):
        yield counts
