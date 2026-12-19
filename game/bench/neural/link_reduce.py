"""Isolated host/server message proof for dense, unshared PPO boards.

From game/ run python -B bench/neural/link_reduce.py --cuda on the pinned
E300 image. The default CLI runs the independent CPU implementation only.
No learner imports or patches. The proof validates values synchronously
and times nothing. A later throughput trial must move static checks into
staging, count fallback batches, and include all of that cost.
"""
from functools import lru_cache
import re

import torch


WIDTH = 48
WIDE = 32


def ordinary(messages, links):
    """Original Policy._members scatters, including zero sends to self."""
    out = torch.zeros_like(messages)
    origin = torch.arange(links.size(1), device=links.device)
    for dest in links.unbind(2):
        index = torch.where(dest > 0, dest - 1, origin)
        sent = messages * (dest > 0).unsqueeze(-1)
        out.scatter_add_(1, index.unsqueeze(-1).expand_as(sent), sent)
    return out


def _wide(links):
    # Include the null self-send in each channel's contributor count.
    if links.size(1) < WIDE:
        return False
    origin = torch.arange(1, links.size(1)+1, device=links.device, dtype=links.dtype)
    targets = torch.where(links > 0, links, origin[:, None]).sort(dim=1).values
    return bool((targets[:, WIDE-1:] == targets[:, :1-WIDE]).any())


def _cpu(messages, links):
    # No scatter. Within a source column each observation writes at most once.
    out = torch.zeros_like(messages, dtype=torch.float32)
    for dest in links.unbind(2):
        for i in range(links.size(1)):
            rows, = torch.where(dest[:, i] > 0)
            out[rows, dest[rows, i]-1] += messages[rows, i].float()
        # CPU scatter_add uses a widened accumulator within each channel.
        out = out.to(messages.dtype).float()
    return out.to(messages.dtype)


def _pull(grad, links):
    origin = torch.arange(links.size(1))

    def read(dest):
        index = torch.where(dest > 0, dest - 1, origin)
        return grad.gather(1, index[..., None].expand_as(grad)) * (dest > 0).unsqueeze(-1)
    return read(links[..., 1]) + read(links[..., 0])


@lru_cache(maxsize=1)
def _kernels():
    global tl
    import triton
    import triton.language as tl

    @triton.jit
    def deliver(X, L, Y, slots, columns: tl.constexpr):
        # Candidate writers are senders, in [all hosts, all servers] order.
        k = tl.program_id(0)
        base = tl.program_id(1) * slots
        dst = tl.load(L + 2 * (base + k % slots) + k // slots)
        if (dst > 0) & (dst <= slots):
            pos = tl.arange(0, columns)
            ix = L + 2 * (base + pos)
            host = tl.where(tl.load(ix, mask=pos < slots, other=0) == dst, pos, slots)
            server = tl.where(tl.load(ix + 1, mask=pos < slots, other=0) == dst, pos, slots)
            i = tl.min(host, axis=0)
            j = tl.min(server, axis=0)
            if k == tl.where(i < slots, i, j + slots):
                # Only the first live sender writes. Parallel reductions
                # operate on indices, never on floating point contributions.
                f = tl.arange(0, 64)
                value = tl.full((64,), 0., tl.float32)
                while i < slots:
                    value += tl.load(X + (base+i)*48 + f, mask=f < 48, other=0.).to(tl.float32)
                    i = tl.min(tl.where(host > i, host, slots), axis=0)
                # Deterministic CUDA reduces the second channel separately
                # before adding it to the stored, rounded first result.
                first = value.to(X.dtype.element_ty).to(tl.float32)
                value = tl.full((64,), 0., tl.float32)
                while j < slots:
                    value += tl.load(X + (base+j)*48 + f, mask=f < 48, other=0.).to(tl.float32)
                    j = tl.min(tl.where(server > j, server, slots), axis=0)
                tl.store(Y + (base+dst-1)*48 + f, first + value, mask=f < 48)

    @triton.jit
    def pull(X, L, Y, slots):
        base = tl.program_id(1) * slots
        src = base + tl.program_id(0)
        a = tl.load(L + 2*src + 1)
        b = tl.load(L + 2*src)
        f = tl.arange(0, 64)
        # A null self-send multiplies the source's own gradient by zero.
        # Replacing that product with +0 changes the sign bit for empty rows.
        ia = tl.where(a > 0, base+a-1, src)
        ib = tl.where(b > 0, base+b-1, src)
        ga = tl.load(X + ia*48 + f, mask=f < 48, other=0.).to(tl.float32)
        gb = tl.load(X + ib*48 + f, mask=f < 48, other=0.).to(tl.float32)
        tl.store(Y + src*48 + f, ga * (a > 0).to(tl.float32) + gb * (b > 0).to(tl.float32), mask=f < 48)

    return deliver, pull


@lru_cache(maxsize=32)
def _launcher(device, dtype, columns):
    """The frozen image has no host C compiler. Check the E300 CUDA ABI."""
    from torch.cuda._utils import _cuda_load_module
    import triton
    from triton.backends.compiler import GPUTarget
    from triton.compiler import ASTSource

    if triton.__version__ != '3.5.1' or torch.__version__.split('+')[0] != '2.9.1':
        raise RuntimeError('Unverified CUDA launcher versions')
    major, minor = torch.cuda.get_device_capability(device)
    fn = _kernels()[0 if columns else 1]
    pointer = '*fp32' if dtype == torch.float32 else '*bf16'
    types = [pointer, '*i32', pointer, 'i32'] + (['constexpr'] if columns else [])
    ast = ASTSource(fn, signature=dict(zip(fn.arg_names, types, strict=True)),
                    constexprs=dict(columns=columns) if columns else {})
    binary = triton.compile(ast, target=GPUTarget('cuda', 10*major+minor, 32), options=dict(num_warps=1))
    meta = binary.metadata
    decl = binary.asm['ptx'].split('.entry ' + meta.name + '(', 1)[1].split(')', 1)[0]
    if (re.findall(r'\.param\s+\.(\w+)', decl) != ['u64']*3 + ['u32'] + ['u64']*2
            or meta.num_warps != 1 or meta.num_ctas != 1 or meta.shared
            or meta.global_scratch_size or meta.profile_scratch_size):
        raise RuntimeError('Unexpected link kernel launch layout')
    return _cuda_load_module(binary.asm['cubin'], [meta.name])[meta.name]


def _cuda(x, links, backward):
    n, slots, _ = x.shape
    columns = 0 if backward else 1 << (slots-1).bit_length()
    out = x.new_empty(x.shape) if backward else x.new_zeros(x.shape)
    with torch.cuda.device(x.device):
        launch = _launcher(x.device, x.dtype, columns)
        grid = (slots if backward else slots*2, n, 1)
        # Two unused scratch pointers required by the pinned PTX ABI.
        launch(grid=grid, block=(32, 1, 1), args=[x.contiguous(), links, out, slots, out, out])
    return out


class _Route(torch.autograd.Function):
    @staticmethod
    def forward(ctx, messages, links):
        ctx.save_for_backward(links)
        return _cuda(messages, links, False) if messages.is_cuda else _cpu(messages, links)

    @staticmethod
    @torch.autograd.function.once_differentiable
    def backward(ctx, grad):
        links, = ctx.saved_tensors
        if not torch.isfinite(grad).all():
            raise ValueError('Nonfinite incoming link gradient')
        return (_cuda(grad, links, True) if grad.is_cuda else _pull(grad, links)), None


def route(messages, links, counts=None):
    """Checked proof only. links[n, b, 2] contains local 1-based slots, zero for absent."""
    if (messages.ndim != 3 or messages.size(-1) != WIDTH or not 0 < len(messages) <= 65535
            or not 0 < messages.size(1) <= 256 or messages.device.type not in ('cpu', 'cuda')
            or messages.dtype not in (torch.float32, torch.bfloat16)
            or links.shape != (*messages.shape[:2], 2) or links.device != messages.device
            or links.dtype not in (torch.int32, torch.int64)):
        raise ValueError('Expected dense 48-wide messages and two local link columns')
    if messages.is_cuda and (not torch.are_deterministic_algorithms_enabled()
                             or torch.is_deterministic_algorithms_warn_only_enabled()):
        raise ValueError('Requires strict deterministic CUDA')
    if (links < 0).any() or (links > messages.size(1)).any() or not torch.isfinite(messages).all():
        raise ValueError('Invalid local link or nonfinite message')
    wide = _wide(links)
    if counts is not None:
        counts['fallback' if wide else 'ordered'] += 1
    if wide:
        return ordinary(messages, links)
    return _Route.apply(messages, links.to(torch.int32).contiguous())


def _same(a, b, name):
    if a.dtype != b.dtype or not torch.equal(a.contiguous().view(torch.uint8), b.contiguous().view(torch.uint8)):
        raise AssertionError(f'{name}: {int((a != b).sum())} unequal, '
                             f'{int((a.signbit() != b.signbit()).sum())} sign differences, '
                             f'max error {float((a.detach().float()-b.detach().float()).abs().max())}')


def prove(device):
    """Compare real-width forwards and strided adjoints, including fallback coverage."""
    from collections import Counter
    if not torch.are_deterministic_algorithms_enabled():
        raise RuntimeError('Enable deterministic algorithms for the proof')
    if device == 'cuda':
        import os
        if os.environ.get('TRITON_INTERPRET') == '1' or not torch.cuda.is_bf16_supported():
            raise RuntimeError('Expected compiled BF16-capable CUDA')
    counts = Counter()
    for dtype in (torch.float32, torch.bfloat16):
        rng = torch.Generator().manual_seed(359)
        for slots, fan in ((1, 0), (11, 3), (112, 28), (180, 31), (180, 32), (256, 80)):
            board = torch.zeros(7, slots, 32, dtype=torch.int32)
            links = board[..., 20:22]
            x = torch.randn(7, slots, WIDTH, generator=rng)
            if fan:
                # One empty observation, separate host/server cases, then
                # mixed receivers, duplicates, self-links and cancellation.
                links[1, :fan, 0] = links[2, :fan, 1] = 1
                links[3, :fan] = 1
                links[4, 1:fan] = 1  # also the receiver's null contribution
                links[5, ::5, 0] = torch.arange(1, slots+1, 5)
                links[5, -1, 1] = slots
                links[6, :3, 0] = 1
                links[6, 3, 1] = 1
                x[6, :3, 0] = torch.tensor([2.**30, -2.**30, 1.])
                x[6, :3, 1] = torch.tensor([512., 1., -512.])
                x[6, :3, 2] = torch.tensor([512., 1., 0.])
                x[6, 3, 2] = -512.
                x[6, :3, 3] = torch.tensor([2.**30, 1., -2.**30])
            x = x.to(device=device, dtype=dtype).requires_grad_()
            links = board.to(device)[..., 20:22]
            grad = torch.randn(7, WIDTH, slots, generator=rng).to(device=device, dtype=dtype).transpose(1, 2)
            before = grad.clone()
            expected = ordinary(x, links)
            mode = 'fallback' if fan >= WIDE else 'ordered'
            n = counts[mode]
            candidate = route(x, links, counts)
            label = f'{device} {dtype} slots={slots} fan={fan}'
            if counts[mode] != n+1:
                raise AssertionError(f'{label}: wrong route')
            _same(candidate, expected, f'{label} forward')
            _same(torch.autograd.grad(candidate, x, grad)[0], torch.autograd.grad(expected, x, grad)[0],
                  f'{label} backward')
            _same(grad, before, f'{label} upstream')
    return dict(counts)


if __name__ == '__main__':
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cuda', action='store_true')
    args = parser.parse_args()
    torch.use_deterministic_algorithms(True)
    print('exact', 'cuda' if args.cuda else 'cpu', prove('cuda' if args.cuda else 'cpu'))
