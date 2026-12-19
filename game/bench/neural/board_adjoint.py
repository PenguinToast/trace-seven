"""E352 CPU reference for a joint PPO board gradient. Never used by actors.

Apply inject() to a private copy of E300 model.py. The only large backward
buffer is the result itself. The reference reduces each menu channel in
original order on occupied slots. A device implementation would keep the
two sums in registers and assign one writer per destination, as in E300.

From game/ reproduce the four-round counts with CUDA hidden and
python -B bench/neural/board_adjoint.py .neural/actor-e272/segment-a
    --exe .neural/gap-e294/win294.exe
"""
from collections import Counter
from contextlib import contextmanager
from hashlib import sha256
import json
from pathlib import Path
from unittest.mock import patch

import numpy as np
import torch


MODEL = '3a35a1fe6342e048f2f0cd096b1a0b58b257a78201667b35e8f58e30563677dd'
CAPTURE = '70eae9aaa24b2bbfd39f6ca2b47c854efab81f5655fa80fee34ce028629130d0'


def inject(data):
    """Add a training-only branch to the pinned E300 model, retaining both controls."""
    if sha256(data).hexdigest() != MODEL:
        raise ValueError('Expected original E300 model')
    changes = [
        (b"        if menu and (mode != 'padding'", b"""        joint = getattr(self, '_board_adjoint', None) if training else None
        if joint and (menu or not self.linked or self.action_attention is not None):
            raise ValueError('Expected independent ordinary board adjoint')
        if (menu or joint) and (mode != 'padding'"""),
        (b'address = None if menu else', b'address = None if menu or joint else'),
        (b'            if menu:\n', b"""            if joint:
                source, target, last, live_pieces = joint(
                    pieces, actions[:, :, 2].long(), self.destinations(board, actions), board[:, :, 1] == 22)
            elif menu:
"""),
        (b'            last = prior[:, None].float() @ pieces', b"""            if not joint:
                last = prior[:, None].float() @ pieces"""),
    ]
    for old, new in changes:
        if data.count(old) != 1:
            raise ValueError('Unexpected E300 board reads')
        data = data.replace(old, new)
    return data


def _read(pieces, slot):
    # Keep malformed pointers out of bounds, including at board boundaries.
    null = slot == 0
    index = torch.where(null, 0, slot - 1)
    return pieces.gather(1, index[..., None].expand(-1, -1, pieces.size(2))).masked_fill_(null[..., None], 0)


class _Board(torch.autograd.Function):
    @staticmethod
    def forward(ctx, pieces, source, target, prior, counts):
        # Zone 22 appears at most once per board. Never silently pick the
        # first of two malformed previous actions.
        if (prior.sum(1) > 1).any():
            raise ValueError('Multiple prior actions')
        last = prior.long() @ torch.arange(1, pieces.size(1)+1)
        previous = _read(pieces, last[:, None])
        if torch.is_autocast_enabled('cpu'):
            previous = previous.to(torch.get_autocast_dtype('cpu'))
        ctx.save_for_backward(source, target, last)
        ctx.counts = counts
        return _read(pieces, source), _read(pieces, target), previous, pieces

    @staticmethod
    def backward(ctx, first, second, previous, dense):
        source, target, last = ctx.saved_tensors
        _, slots, width = dense.shape
        # The input may be an overlapping view of the live board + menu
        # attention gradient. Never write through it. The original graph
        # receives the attention gradient, then the prior, then the menu.
        out = dense.clone(memory_format=torch.contiguous_format).view(-1, width)
        row, = torch.where(last != 0)
        history = row * slots + last[row] - 1
        out[history] += previous[row, 0].float()

        # Group by physical slot within each observation. Preserve per-move
        # order for each channel, including non-contiguous input gradients.
        channels = []
        for index in (source, target):
            rows, cols = torch.where(index != 0)
            channels.append((rows, cols, rows * slots + index[rows, cols] - 1))
        keys, inverse = torch.unique(torch.cat([c[2] for c in channels]), return_inverse=True)
        partials = []
        for grad, (rows, cols, _) in zip((first, second), channels, strict=True):
            part = grad.new_zeros((len(keys), width))
            # Each move column has at most one destination per observation.
            # Unique writes in a column avoid reordered floating reductions.
            for j in range(source.size(1)):
                valid = cols == j
                part[inverse[:len(rows)][valid]] += grad[rows[valid], j]
            partials.append(part)
            inverse = inverse[len(rows):]
        out[keys] += partials[0] + partials[1]
        if ctx.counts is not None:
            ctx.counts.update(batches=1, board=len(out), menu_slots=source.numel(),
                              reads=sum(len(c[0]) for c in channels), menu_written=len(keys),
                              prior=len(history), touched=len(torch.unique(torch.cat((keys, history)))))
        return out.view_as(dense), None, None, None, None


def joint(pieces, source, target, prior, counts=None):
    if (pieces.device.type != 'cpu' or pieces.dtype != torch.float32 or pieces.ndim != 3
            or min(pieces.shape) <= 0 or source.shape != target.shape or source.ndim != 2
            or len(source) != len(pieces) or not 0 < source.size(1) <= 1024
            or any(x.device != pieces.device or x.dtype != torch.long for x in (source, target))
            or prior.device != pieces.device or prior.shape != pieces.shape[:2] or prior.dtype != torch.bool):
        raise ValueError('Expected FP32 CPU board and matching local pointers')
    return _Board.apply(pieces, source, target, prior, counts)


@contextmanager
def board_reads(net):
    if (not net.linked or net._index_mode != 'padding' or hasattr(net, '_board_adjoint')
            or hasattr(net, '_menu_pair')):
        raise ValueError('Expected E300 PPO with catalogue padding')
    counts = Counter()
    with patch.object(net, '_board_adjoint', lambda *a: joint(*a, counts=counts), create=True):
        yield counts


def traffic(board, menu_written, prior, width=192):
    """Logical FP32 board merge traffic only. Excludes the prior BMM/casts,
    all pointer inputs and menu gradients, unrelated GEMMs, cache effects,
    and CPU-only compact reduction workspaces. No measured bandwidth.
    """
    if not (0 <= menu_written <= board and 0 <= prior <= board and width > 0):
        raise ValueError('Bad board traffic counts')
    # E300 zeroes the full menu gradient, writes touched destinations and
    # merges three dense gradients via two adds (2 reads + 1 write each).
    # Candidate copies dense once, reading and writing each affected slot.
    # A prior/menu collision is conservatively charged twice.
    return dict(menu_bytes=(7*board + menu_written)*width*4,
                joint_bytes=(2*board + 2*(menu_written+prior))*width*4)


def _shape(raw):
    # E300 compact 6-pass, width 192, no inferred server destinations.
    row = np.frombuffer(raw, dtype='<i2')
    b, a = map(int, row[:2])
    end = 52 + 32*b
    if b < 1 or a < 1 or len(row) != end + 36*a + b:
        raise ValueError('Unexpected compact observation')
    prior = np.flatnonzero(row[53:end:32] == 22)
    slots = set(row[end:end+36*a].reshape(a, 36)[:, 2:4].ravel().tolist()) - {0}
    if len(prior) > 1 or any(s < 1 or s > b for s in slots):
        raise ValueError('Invalid physical slot or prior')
    return b, a, len(slots), len(prior), int(bool(len(prior) and prior[0]+1 in slots))


def measure(folder, exe):
    """Rebuild both pass layouts, including repeated tail observations."""
    from learning import Sequence, batches
    from native_replay import replay

    paths = [folder / f'{i:04d}.json' for i in range(4)]
    pin = sha256()
    for path in paths:
        audit = json.loads(path.with_suffix('.audit.json').read_bytes())
        for raw in (path.read_bytes(), path.with_suffix('.choices.json').read_bytes(),
                    json.dumps(audit['checked'], sort_keys=True).encode()):
            pin.update(sha256(raw).digest())
    if pin.hexdigest() != CAPTURE:
        raise ValueError('Expected E300 workload, transcript and referee rows')
    counts, rng = Counter(), np.random.default_rng(53)
    for path in paths:
        seats = {}

        def observe(batch):
            for item in batch:
                seats.setdefault((item['i'], item['side']), []).append(_shape(item['row']))

        result = replay(path, exe, observe=observe)
        if len(seats) != 864 or result['complete'] != 432 or result['recovered']:
            raise ValueError('Incomplete E300 replay')
        counts.update(verified=result['complete'], rows=result['rows'])
        sequences = [Sequence(seats[key], 1) for key in sorted(seats)]
        for _ in range(2):
            for blocks in batches(sequences, 16, 1024, rng, bucket=True):
                rows = [s.rows[min(j, len(s.rows)-1)] for s, i in blocks for j in range(i, i+16)]
                b, a, touched, history, shared = zip(*rows)
                counts.update(batches=1, steps=len(rows), board=len(rows)*max(b),
                              menu_slots=len(rows)*max(a), menu_written=sum(touched),
                              prior=sum(history), collisions=sum(shared))
    return dict(stats=counts, traffic=traffic(counts['board'], counts['menu_written'], counts['prior']))


if __name__ == '__main__':
    import argparse
    import sys
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--exe', required=True, type=Path)
    args = parser.parse_args()
    torch.set_num_threads(1)
    print(json.dumps(measure(args.folder, args.exe), indent=2))
