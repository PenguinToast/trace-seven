"""Run two differently padded groups inside one ordered actor graph.

The host routes on the validated seat-visible row dimensions. The simulator,
per-seat GRU, legal menu order and sampler still see one original batch.
Experimental only. Check BF16 outputs and full wall time before adoption.
"""
from collections import Counter
from pathlib import Path
import sys

import torch
from torch.nn import functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_capacity import macs
from actor_compact import HEADER
from actor_speed import OrderedForward
from inference import RolloutGraphs, buffers


# (compact seats, compact board, compact menu, full seats). All full
# seats use the original maximum. See paired_capacity.py for the fit.
FULL = (192, 64)
PLAN = (
    *((n, 160, 32, 0) for n in (1, 4, 8, 16, 32)),
    *((n, 144, 16, k) for n, k in ((48, 16), (80, 16), (112, 16), (160, 32), (288, 32))),
    (352, 128, 16, 32), (0, 160, 32, 16),
    (56, 144, 16, 8), (88, 144, 16, 8), (144, 144, 16, 16), (224, 144, 16, 32),
    (0, 160, 32, 384),
)


def groups(key):
    n, b, a, k = key
    return tuple(shape for shape in ((n, b, a), (k, *FULL)) if shape[0])


def cost(key):
    return sum(map(macs, groups(key)))


ORDER = sorted(PLAN, key=cost)


def route(widths):
    """Fill compact slots in input order, then spill even small rows if necessary."""
    if not widths or any(b < 1 or a < 1 for b, a in widths):
        raise ValueError('Empty or invalid frame')
    if len(widths) > 384 or any(b > FULL[0] or a > FULL[1] for b, a in widths):
        return None
    fits = {}
    for key in ORDER:
        n, b, a, k = key
        if len(widths) > n + k:
            continue
        if (b, a) not in fits:
            fits[b, a] = [i for i, (x, y) in enumerate(widths) if x <= b and y <= a]
        small = fits[b, a][:n]
        if len(widths) - len(small) <= k:
            used = set(small)
            large = [i for i in range(len(widths)) if i not in used]
            return key, ((small, large) if n and k else (small or large,))
    raise ValueError('Missing full-frame fallback')


def allocate(inputs, key):
    static = [buffers(inputs, shape) for shape in groups(key)]
    inverse = inputs[0].new_empty(key[0] + key[3], dtype=torch.long)
    return static, inverse


def stage(static, inputs, rows):
    """Refresh graph inputs, including the inverse permutation and all pad rows."""
    parts, inverse = static
    order = [i for part in rows for i in part]
    # The graph gathers from the concatenation of the two *padded*
    # outputs. Unused slots in either group never reach a real seat.
    restore = [0] * len(inverse)
    start = 0
    for dst, ids in zip(parts, rows, strict=True):
        for j, i in enumerate(ids):
            restore[i] = start + j
        start += len(dst[0])
    index = torch.tensor(order + restore, dtype=torch.long, pin_memory=inverse.is_cuda)
    index = index.to(inverse.device, non_blocking=True)
    inverse.copy_(index[len(order):])
    at = 0
    for part, ids in zip(parts, rows, strict=True):
        count = len(ids)
        for dst, src in zip(part, inputs, strict=True):
            if dst.ndim == 3:
                width = min(src.size(1), dst.size(1))
                src = src[:, :width]
                dst[:, width:].zero_()
                dst = dst[:, :width]
            dst[count:].zero_()
            if count:
                torch.index_select(src, 0, index[at:at+count], out=dst[:count])
        part[2][count:, 0, 1] = 1  # finite attention for dummy seats
        at += count


class PairedGraphs(RolloutGraphs):
    """One capture and one replay per key, irrespective of the number of groups."""

    def __init__(self, net):
        if net.device.type == 'cuda':
            super().__init__(net, True, compact=True)
        else:
            self.net, self.entries, self.oom = net, {}, set()
            self.fallback = self.replays = 0
        self.layout = None
        self.coverage = Counter()

    def _forward(self, static, *, capture=False):
        parts, inverse = static
        width = parts[-1][2].size(1)
        logits, values, after = [], [], []
        for inputs in parts:
            score, value, _, hidden = self.net(*inputs)
            logits.append(F.pad(score, (0, width - score.size(1)), value=-torch.inf))
            values.append(value)
            after.append(hidden)
        return tuple(torch.cat(xs).index_select(0, inverse) for xs in (logits, values, after))

    def __call__(self, state, board, actions, hidden):
        key, rows = self.layout
        inputs = state, board, actions, hidden
        if key not in self.oom and key not in self.entries:
            try:
                static = allocate(inputs, key)
                stage(static, inputs, rows)
                self.entries[key] = self._capture(static) if state.is_cuda else (static, None, None)
            except torch.cuda.OutOfMemoryError:
                static = None
                self.oom.add(key)
        elif key in self.entries:
            stage(self.entries[key][0], inputs, rows)
        if key not in self.entries:
            self.fallback += 1
            return self.net(*inputs)
        static, graph, output = self.entries[key]
        if graph is None:
            output = self._forward(static)
        else:
            graph.replay()
            self.replays += 1
        self.coverage[key] += 1
        logits, values, after = output
        n, width = actions.shape[:2]
        return logits[:n, :width], values[:n], None, after[:n].clone()


class PairedForward(OrderedForward):
    """Reuse the original host guard, wide-link fallback and history ownership."""

    def __init__(self, net, games):
        super().__init__(net, games)
        if net.spec.get('profile') != 'manual-compact-9-pass' or net.width != 192:
            raise ValueError('Expected a width-192 compact 9 actor')
        self.fast = PairedGraphs(net)

    def _pack(self, batch, slots):
        packed = super()._pack(batch, slots)
        self.fast.layout = None
        if self.ordered:
            self.fast.layout = route([HEADER.unpack_from(x['row'])[:2] for x in batch])
            if self.fast.layout is None:
                # The baseline also has captures for larger worker counts.
                self.stats['ordered'] -= len(batch)
                self.stats['ordinary'] += len(batch)
                self.ordered = False
            else:
                self.upload_bytes += 8 * (len(batch) + sum(s[0] for s in groups(self.fast.layout[0])))
        return packed

    def step(self, batch, *, bf16):
        if self.model.device.type == 'cuda' and not bf16:
            raise ValueError('Both CUDA paths require BF16')
        return super().step(batch, bf16=bf16)
