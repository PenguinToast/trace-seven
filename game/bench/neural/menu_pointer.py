"""E300 disposable PPO worker. Both arms use E288's no-prefill setting.

On a private E288 package call inject(model_bytes) once before sealing it,
then run menu_pointer.py {no-prefill,menu} with unmodified native arguments.
The menu arm replaces only two training gathers and their adjoint. It uses
the CPU reference on CPU and requires Triton on CUDA. No actor changes.
"""
from contextlib import contextmanager
from functools import lru_cache
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))

MODES = ('no-prefill', 'menu')
MODEL = 'e69d776e1272c52f53a7b09abdb87b9717aababc05e4a372c349db0dd85a1df0'


def inject(data):
    """Byte-checked offline adaptation of the frozen E288 model only."""
    data = data.replace(b'\r\n', b'\n')
    if sha256(data).hexdigest() != MODEL:
        raise ValueError('Expected the E288 model')
    pad = b'        address = F.pad(pieces, (0, 0, 1, 0))\n'
    reads = (b'            source = lookup(actions[:, :, 2].long())\n'
             b'            target = lookup(self.destinations(board, actions))\n')
    if data.count(pad) != 1 or data.count(reads) != 1:
        raise ValueError('Unexpected addresses in frozen source')
    return data.replace(pad, b"""        menu = getattr(self, '_menu_pair', None) if training else None
        if menu and (mode != 'padding' or compute_belief or registered or board_layout is not None
                     or readout_layout is not None or link_bounds is not None or pack_moves):
            raise ValueError('Menu pointers require ordinary dense padded PPO')
        address = None if menu else F.pad(pieces, (0, 0, 1, 0))
""").replace(reads, b"""            if menu:
                source, target = menu(pieces, actions[:, :, 2].long(), self.destinations(board, actions))
            else:
                source = lookup(actions[:, :, 2].long())
                target = lookup(self.destinations(board, actions))
""")


def _ordered_cpu(shape, source, target, first, second):
    """Independent channel sums in original move order, including duplicates."""
    import torch
    out = first.new_zeros(shape)
    for index, values in ((source, first), (target, second)):
        part = torch.zeros_like(out)
        for j in range(index.size(1)):
            rows, = torch.where(index[:, j] != 0)
            # The observation key is unique within this single menu column.
            part[rows, index[rows, j] - 1] += values[rows, j]
        out.add_(part)
    return out


@lru_cache(maxsize=1)
def _kernel():
    # Keep analysis and CPU-only imports independent of Triton.
    global tl
    import triton
    import triton.language as tl

    @triton.jit
    def reverse(S, T, GS, GT, OUT, board, menu, width: tl.constexpr,
                columns: tl.constexpr, features: tl.constexpr):
        # Each nonzero physical slot has exactly one writer: its first
        # occurrence in [source, target]. Null and padded rows need no work.
        k = tl.program_id(0)
        row = tl.program_id(1)
        start = row * menu
        where = start + k % menu
        slot = tl.where(k < menu, tl.load(S + where), tl.load(T + where))
        if (slot > 0) & (slot <= board):
            pos = tl.arange(0, columns)
            src = tl.load(S + start + pos, mask=pos < menu, other=0)
            dst = tl.load(T + start + pos, mask=pos < menu, other=0)
            si = tl.where(src == slot, pos, menu)
            ti = tl.where(dst == slot, pos, menu)
            i = tl.min(si, axis=0)
            j = tl.min(ti, axis=0)
            if k == tl.where(i < menu, i, j + menu):
                # Reduce addresses, never floats, in parallel. Combining the
                # two sums earlier changes shared-destination rounding.
                f = tl.arange(0, features)
                a = tl.full((features,), 0., tl.float32)
                b = tl.full((features,), 0., tl.float32)
                while i < menu:
                    a += tl.load(GS + (start + i) * width + f, mask=f < width, other=0.)
                    i = tl.min(tl.where(si > i, si, menu), axis=0)
                while j < menu:
                    b += tl.load(GT + (start + j) * width + f, mask=f < width, other=0.)
                    j = tl.min(tl.where(ti > j, ti, menu), axis=0)
                tl.store(OUT + (row * board + slot - 1) * width + f, a + b, mask=f < width)

    return reverse


@lru_cache(maxsize=64)
def _compiled(device, width, columns, features):
    """Compile without a host C compiler on the fixed E300 training image."""
    import re
    import torch
    from torch.cuda._utils import _cuda_load_module
    import triton
    from triton.compiler import ASTSource
    from triton.backends.compiler import GPUTarget

    if triton.__version__ != '3.5.1' or torch.__version__.split('+')[0] != '2.9.1':
        raise RuntimeError('Unverified E300 CUDA launcher versions')
    major, minor = torch.cuda.get_device_capability(device)
    fn = _kernel()
    types = ['*i64', '*i64', '*fp32', '*fp32', '*fp32', 'i32', 'i32'] + ['constexpr'] * 3
    ast = ASTSource(fn, signature=dict(zip(fn.arg_names, types, strict=True)),
                    constexprs=dict(width=width, columns=columns, features=features))
    binary = triton.compile(ast, target=GPUTarget('cuda', 10*major+minor, 32), options=dict(num_warps=1))
    meta = binary.metadata
    decl = binary.asm['ptx'].split('.entry ' + meta.name + '(', 1)[1].split(')', 1)[0]
    params = re.findall(r'\.param\s+\.(\w+)', decl)
    if (params != ['u64'] * 5 + ['u32'] * 2 + ['u64'] * 2 or meta.num_warps != 1
            or meta.num_ctas != 1 or meta.shared or meta.global_scratch_size or meta.profile_scratch_size):
        raise RuntimeError('Unexpected menu kernel parameter or scratch layout')
    return _cuda_load_module(binary.asm['cubin'], [meta.name])[meta.name]


def _ordered_triton(shape, source, target, first, second):
    import triton
    n, b, d = shape
    m = source.size(1)
    out = first.new_zeros(shape)
    tensors = [source.contiguous(), target.contiguous(), first.contiguous(), second.contiguous(), out]
    columns, features = triton.next_power_of_2(m), triton.next_power_of_2(d)
    if first.is_cuda:
        launch = _compiled(first.device, d, columns, features)
        # The last two unused ABI pointers are full-width device addresses.
        launch(grid=(2*m, n, 1), block=(32, 1, 1), args=tensors + [b, m, out, out])
    else:
        _kernel()[(2*m, n)](*tensors, b, m, d, columns, features, num_warps=1)
    return out


@lru_cache(maxsize=1)
def _operator():
    import torch

    class Pair(torch.autograd.Function):
        @staticmethod
        def forward(ctx, pieces, source, target, counts):
            ctx.save_for_backward(source, target)
            ctx.shape = pieces.shape
            ctx.counts = counts

            def lookup(index):
                # Keep gather's local bounds checks on both devices, including
                # malformed negative offsets. Only address zero means absent.
                empty = index == 0
                slot = torch.where(empty, 0, index - 1)
                values = pieces.gather(1, slot[..., None].expand(-1, -1, pieces.size(2)))
                return values.masked_fill_(empty[..., None], 0.)

            return lookup(source), lookup(target)

        @staticmethod
        def backward(ctx, first, second):
            source, target = ctx.saved_tensors
            if first.is_cuda:
                with torch.cuda.device(first.device):
                    grad = _ordered_triton(ctx.shape, source, target, first, second)
            else:
                grad = _ordered_cpu(ctx.shape, source, target, first, second)
            if ctx.counts is not None:
                ctx.counts['backward'] += 1
            return grad, None, None, None
    return Pair


def pair(pieces, source, target, counts=None):
    """FP32 board with local, one-based integer pointers. No zero row allocation."""
    import torch
    if (pieces.device.type not in ('cpu', 'cuda') or pieces.ndim != 3
            or pieces.dtype != torch.float32 or min(pieces.shape) < 1
            or source.shape != target.shape or source.ndim != 2 or len(source) != len(pieces)
            or not 0 < source.size(1) <= 1024 or pieces.size(2) > 512 or len(source) > 65535
            or max(pieces.numel(), source.numel()*pieces.size(2)) >= 2**31
            or any(t.device != pieces.device or t.dtype != torch.long for t in (source, target))):
        raise ValueError('Expected FP32 pieces and matching local menu pointers')
    if counts is not None:
        counts['forward'] += 1
        counts['board'] += pieces.size(0)*pieces.size(1)
        counts['actions'] += source.numel()
    return _operator().apply(pieces, source, target, counts)


@contextmanager
def menu_reads(net):
    if not net.linked or net._index_mode != 'padding' or hasattr(net, '_menu_pair'):
        raise ValueError('Expected an ordinary v2 PPO policy with catalogue padding')
    counts = dict(forward=0, backward=0, board=0, actions=0)
    with patch.object(net, '_menu_pair', lambda *inputs: pair(*inputs, counts), create=True):
        yield counts


def _validate(counts, metrics):
    if (not isinstance(counts, dict) or set(counts) != {'forward', 'backward', 'board', 'actions'}
            or any(type(x) is not int or x <= 0 for x in counts.values())
            or counts['forward'] != counts['backward']
            or counts['forward'] > metrics['padding']['steps']['allocated']
            or any(counts[k] != metrics['padding'][k]['allocated'] for k in ('board', 'actions'))):
        raise ValueError('Incomplete menu reads or gradient writes')


def run(mode, args):
    import native
    import prefill_bench
    if mode not in MODES:
        raise ValueError('Expected no-prefill or menu')
    if mode == 'no-prefill':
        return prefill_bench.run(mode, args)
    epoch = native.epoch

    def measured(net, *a, **kw):
        with menu_reads(net) as counts:
            metrics = epoch(net, *a, **kw)
        _validate(counts, metrics)
        print(json.dumps(dict(menu_reads=counts)), flush=True)
        return metrics

    with patch.object(native, 'epoch', measured):
        return prefill_bench.run('no-prefill', args)


def evidence(rows, mode, rounds, cuda):
    import prefill_bench
    if mode not in MODES:
        raise ValueError('Invalid menu benchmark arm')
    reads, plain = [], []
    for i, row in enumerate(rows):
        if 'menu_reads' not in row:
            plain.append(row)
            continue
        if (mode != 'menu' or set(row) != {'menu_reads'} or i + 2 >= len(rows)
                or rows[i+1] != {'ppo_prefill': False} or 'ppo' not in rows[i+2]):
            raise ValueError('Unexpected menu marker')
        _validate(row['menu_reads'], rows[i+2]['ppo'])
        reads.append(row['menu_reads'])
    if mode == 'menu' and len(reads) != 2 * rounds:
        raise ValueError('Missing menu coverage')
    data = prefill_bench.evidence(plain, 'no-prefill', rounds, cuda)
    return dict(data, mode=mode, menu_reads=reads)


def compare(first, second):
    from actor_meter import COUNTS
    if {first['mode'], second['mode']} != set(MODES):
        raise ValueError('Expected one no-prefill and one menu arm')

    def signature(run):
        actor = run['actor']
        n = 2 * len(actor['dispatch'])
        if (not n or run['ppo_prefill'] != [False] * n or actor['mode'] != 'stock'
                or len(run['menu_reads']) != (n if run['mode'] == 'menu' else 0)):
            raise ValueError('Changed actor or PPO treatments')
        return (actor['dispatch'], run['graph_activity'], run['reused_rounds'],
                {k: tuple(v[name] for name in COUNTS) for k, v in actor['bands'].items()})
    if signature(first) != signature(second):
        raise ValueError('Changed actor dispatch, transfers, graphs or credit reuse')


if __name__ == '__main__':
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    import native
    run(sys.argv[1], native.arguments(sys.argv[2:]))
