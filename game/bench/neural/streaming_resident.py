"""E807. Stage a grouped PPO rollout without first allocating dense board tables.

From game/ run streaming_resident.py a with CUDA hidden for the E804 parity
check. Input sequences must be trusted rollout arrays and stay immutable for
the duration of stage(). The Rust pass holds no pointers after it returns.
"""
import argparse
import ctypes as ct
import json
import os
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compact_resident
from encoder_pack import Layout
from model import STATE
from stream_fixture import require


LIBRARY = Path(os.getenv('TRACE7_COMPACT_STREAM_LIBRARY', '.neural/compact-e807/compact_stream.dll'))
LENGTH = 16


class _View(ct.Structure):
    _fields_ = ([(k, ct.c_size_t) for k in ('blocks', 'pieces', 'moves', 'options', 'edges')] +
                [(k, ct.c_void_p) for k in ('board', 'actions', 'states', 'info', 'indices', 'shapes',
                                           'representatives', 'menus', 'links', 'prior', 'back', 'offsets')])


def _bindings(library):
    dll = ct.PyDLL(str(Path(library).resolve(strict=True)))
    array = np.ctypeslib.ndpointer(np.uintp, flags=('C_CONTIGUOUS', 'ALIGNED'))
    run, free = dll.trace7_compact_stream_v1, dll.trace7_compact_free_v1
    run.argtypes = [array, ct.c_size_t, array, ct.c_size_t, ct.c_size_t, ct.POINTER(_View)]
    run.restype = ct.c_void_p
    free.argtypes = [ct.c_void_p]
    free.restype = None
    return run, free


def _array(address, dtype, *shape):
    require(address and address % ct.alignment(dtype) == 0, 'Missing or misaligned native table')
    return np.ctypeslib.as_array(ct.cast(address, ct.POINTER(dtype)), shape=shape)


def _own(device, address, dtype, *shape):
    # Borrowed native memory expires on return from stage. CPU outputs
    # must copy too. CUDA uploads are synchronous for the same reason.
    return torch.from_numpy(_array(address, dtype, *shape)).to(device, copy=True)


class _Cache(compact_resident.CompactResident):
    def __init__(self, sequences, device, lengths):
        self.device, self.length = torch.device(device), LENGTH
        self.sequences, self.index = sequences, {}
        self.labels = self._counts = None
        self.share_board = self.bound_links = False
        self.board_rows_projected = self.packed_action_rows = self.dense_action_slots = 0
        targets = np.empty((sum(lengths), 4), np.float32)
        hidden, pos = [], 0
        for seq, n in zip(sequences, lengths, strict=True):
            require(seq.behavior is not None and len(seq.behavior) == n
                    and all(getattr(seq, k, None) is None for k in ('value_weights', 'hazard', 'milestones'))
                    and all(isinstance(x, np.ndarray) and x.shape == (n,) for x in (seq.returns, seq.advantages)),
                    'Expected ordinary credited seat histories')
            dst = targets[pos:pos+n]
            dst[:, 0], dst[:, 1] = seq.returns, 1.
            dst[:, 2], dst[:, 3] = [entry[0] for entry in seq.behavior], seq.advantages
            for start in range(0, n, LENGTH):
                self.index[id(seq), start] = len(hidden)
                memory = seq.behavior[start][2]
                require(isinstance(memory, np.ndarray) and memory.ndim == 1 and memory.size,
                        'Missing input memory')
                hidden.append(memory)
            pos += n
        self.targets = torch.from_numpy(targets).to(self.device)
        self.hidden = torch.from_numpy(np.stack(hidden)).to(self.device)

    def attach(self, view, indices):
        device, n = self.device, len(self.targets)
        shapes = _array(view.shapes, ct.c_int64, view.blocks, 3)
        require((shapes > 0).all() and shapes[:, 2].max() <= LENGTH and shapes[:, 2].sum() == n,
                'Invalid recurrent block shape')
        self.shapes = [(b, a, False, steps) for b, a, steps in shapes.tolist()]
        self.board = _own(device, view.board, ct.c_int16, 1+view.pieces+n, 32)
        self.actions = _own(device, view.actions, ct.c_int16, 1+view.moves, 36)
        self.states = _own(device, view.states, ct.c_int16, n+1, STATE)
        self.info = _own(device, view.info, ct.c_int64, n, 6)
        self.rows = torch.from_numpy(indices).to(device, copy=True)
        self.bpos = torch.arange(int(shapes[:, 0].max()), device=device)
        self.apos = torch.arange(int(shapes[:, 1].max()), device=device)
        self.valid = torch.from_numpy(np.arange(LENGTH) < shapes[:, 2:3]).to(device)


class _Layout(Layout):
    def __init__(self, cache, view, size, pieces, moves):
        self.cache = cache
        device = cache.device
        require(view.blocks == len(cache.index) and 0 < view.pieces <= pieces
                and 0 < view.options <= view.moves == moves and view.edges <= 2*pieces,
                'Invalid native table lengths')
        indices = _array(view.indices, ct.c_int64, view.blocks, LENGTH)
        require(indices.min() >= 0 and indices.max() < size, 'Invalid native block indices')
        offsets = _array(view.offsets, ct.c_int32, view.blocks+1, 3)
        self.widths = np.diff(offsets, axis=0)
        self.counts = offsets[-1].tolist()
        require(not offsets[0].any() and self.counts == [view.pieces, view.options, view.edges]
                and (self.widths >= [1, 1, 0]).all(), 'Invalid native group boundaries')
        cache.attach(view, indices)
        self.tables = [_own(device, p, ct.c_int32, count+1, width)
                       for p, count, width in zip((view.representatives, view.menus, view.links),
                                                  self.counts, (2, 4, 3), strict=True)]
        self.prior = torch.from_numpy(_array(view.prior, ct.c_int32, size)[indices]).to(device)
        self.back = _own(device, view.back, ct.c_int32, 1+moves)
        self.starts = torch.from_numpy(offsets[:-1].astype(np.int64)).to(device)
        self.width = torch.from_numpy(self.widths).to(device)
        self.columns = torch.arange(max(1, int(self.widths.max())), device=device)
        self.bits = 1 << torch.arange(LENGTH, device=device, dtype=torch.int32)


def stage(sequences, spec, device, library=LIBRARY, *, chunk_blocks=32):
    """Borrow original rows under the GIL. Return an owning encoder_pack.Layout."""
    dims = spec.get('dimensions', {})
    require(spec.get('version') == 2 and STATE == 48 and np.dtype(np.uintp).itemsize == 8
            and (dims.get('state'), dims.get('board'), dims.get('actions')) == (48, 32, 36)
            and sequences and len({id(s) for s in sequences}) == len(sequences)
            and type(chunk_blocks) is int and 1 <= chunk_blocks <= 256,
            'Expected distinct v2 seats and 1 to 256 recurrent blocks per chunk')
    lengths = [len(s.rows) for s in sequences]
    size = sum(lengths)
    require(min(lengths) > 0 and size < 2**30, 'Empty or oversized rollout')
    retained = [row for s in sequences for row in s.rows]
    require(len(retained) == size, 'Missing rollout rows')
    descriptors = []
    pieces = moves = 0
    dtype = np.dtype(np.int16)
    for row in retained:
        if (type(row) is not np.ndarray or row.dtype != dtype or row.ndim != 1
                or not row.flags.c_contiguous or not row.flags.aligned or row.size < 52):
            raise ValueError('Expected an aligned contiguous int16 row')
        b, a = int(row[0]), int(row[1])
        if min(b, a) < 1 or row.size != 52+33*b+36*a:
            raise ValueError('Incompatible PPO row')
        pieces += b
        moves += a
        descriptors.extend((row.ctypes.data, row.size))
    require(max(pieces, moves) < 2**30-1, 'Oversized PPO table')
    cache = _Cache(sequences, device, lengths)
    run, free = _bindings(library)
    view = _View()
    handle = run(np.asarray(descriptors, np.uintp), size, np.asarray(lengths, np.uintp),
                 len(lengths), chunk_blocks, ct.byref(view))
    require(handle, 'Invalid streaming PPO row or group')
    try:
        return _Layout(cache, view, size, pieces, moves)
    finally:
        free(handle)


def replay(arm, library, encoder, chunk_blocks):
    from encoder_graph import CAPACITIES
    from learning import batches
    from resident import Resident
    from scatter_stage import BASE, histories, SPEC

    torch.set_num_threads(1)
    seqs, evidence = histories(arm)
    reference = compact_resident.stage(Resident(seqs, SPEC, LENGTH, 'cpu', beliefs=False), 'cpu', encoder)
    streamed = stage(seqs, SPEC, 'cpu', library, chunk_blocks=chunk_blocks)
    require(reference.counts == streamed.counts and np.array_equal(reference.widths, streamed.widths),
            'Changed encoder widths')
    for layout in (reference, streamed):
        layout.columns = torch.arange(max(len(layout.columns), max(map(max, CAPACITIES))))
    opts = json.loads((BASE/'control'/'graph'/(arm+'-graph')/'args.json').read_bytes())
    require(opts['bucket'] is True and opts['length'] == LENGTH and opts['batch'] == 1024,
            'Unexpected recurrent batch settings')
    rng = np.random.default_rng(opts['seed'])
    groups = padded = 0
    for _ in range(2):
        order = []
        for blocks in batches(seqs, LENGTH, 1024, rng, bucket=True):
            order.extend(streamed.cache.index[id(s), i] for s, i in blocks)
            padded += compact_resident.compare(reference, streamed, blocks)
            groups += 1
        require(sorted(order) == list(range(len(streamed.cache.index))), 'Incomplete seat histories')
    return dict(evidence, chunk_blocks=chunk_blocks, counts=streamed.counts,
                blocks=len(streamed.cache.index), batches=groups, padded=padded)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('arm', choices=('a', 'b'))
    parser.add_argument('--library', type=Path, default=LIBRARY)
    parser.add_argument('--encoder', type=Path, default=Path('.neural/encoder-e627/union_pack.dll'))
    parser.add_argument('--chunk-blocks', type=int, default=32)
    args = parser.parse_args()
    print(json.dumps(replay(args.arm, args.library, args.encoder, args.chunk_blocks), allow_nan=False))
