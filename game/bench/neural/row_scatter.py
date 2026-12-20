"""E790. Benchmark-only CPU staging of credited v2 rows for the shared PPO encoder."""
import ctypes as ct
from pathlib import Path

import numpy as np
import torch

from model import STATE
from resident import Resident


def _scatter(library):
    # Keep the GIL for the synchronous borrow. No pointer, descriptor or
    # Python callback is stored in the DLL or attached to the Resident.
    fn = ct.PyDLL(str(Path(library).resolve(strict=True))).trace7_row_scatter_v1
    flags = ('C_CONTIGUOUS', 'ALIGNED', 'WRITEABLE')
    words = np.ctypeslib.ndpointer(np.int16, ndim=2, flags=flags)
    meta = np.ctypeslib.ndpointer(np.int64, ndim=2, flags=flags)
    source = np.ctypeslib.ndpointer(np.uintp, flags=flags)
    size = ct.c_size_t
    fn.argtypes = [source, size, source, size, words, size, words, size, words, meta, meta, meta, size]
    fn.restype = ct.c_int32
    return fn


class Scattered(Resident):
    """Same fields and gather as Resident(sequences, spec, 16, 'cpu', beliefs=False).

    Trusted ordinary rollout arrays only. As with Resident, input storage
    must stay immutable throughout construction, including any native writers.
    """
    def __init__(self, sequences, spec, library):
        dims = spec.get('dimensions', {})
        if (spec.get('version') != 2 or STATE != 48 or np.dtype(np.uintp).itemsize != 8
                or (dims.get('state'), dims.get('board'), dims.get('actions')) != (48, 32, 36)
                or not sequences or len({id(s) for s in sequences}) != len(sequences)):
            raise ValueError('Expected distinct v2 seat sequences on a 64-bit host')
        lengths = [len(s.rows) for s in sequences]
        size = sum(lengths)
        if not min(lengths) or size >= 2**30:
            raise ValueError('Empty or oversized rollout')
        self.device, self.length = torch.device('cpu'), 16
        self.sequences, self.index = sequences, {}
        self.labels = self._counts = None
        self.share_board = self.bound_links = False
        self.board_rows_projected = self.packed_action_rows = self.dense_action_slots = 0
        targets = np.empty((size, 4), np.float32)
        hidden = []
        pos = 0
        # Hold direct references until the native call has returned, even
        # when a seat supplies row views backed by a shared allocation.
        retained = []
        for s, n in zip(sequences, lengths, strict=True):
            if (s.behavior is None or len(s.behavior) != n
                    or any(getattr(s, name, None) is not None for name in ('value_weights', 'hazard', 'milestones'))
                    or any(not isinstance(x, np.ndarray) or x.shape != (n,) for x in (s.returns, s.advantages))):
                raise ValueError('Expected complete ordinary PPO credit')
            retained.extend(s.rows)
            dst = targets[pos:pos+n]
            dst[:, 0], dst[:, 1] = s.returns, 1.
            dst[:, 2], dst[:, 3] = [entry[0] for entry in s.behavior], s.advantages
            for j in range(0, n, self.length):
                self.index[id(s), j] = len(hidden)
                memory = s.behavior[j][2]
                if not isinstance(memory, np.ndarray) or memory.ndim != 1 or not memory.size:
                    raise ValueError('Missing input memory')
                hidden.append(memory)
            pos += n
        if len(retained) != size:
            raise ValueError('Missing rollout rows')
        # Validate physical extents before allocating. The DLL independently
        # checks every header against the borrowed length and output capacities.
        descriptors = []
        pieces = moves = 1
        dtype = np.dtype(np.int16)
        for row in retained:
            if (type(row) is not np.ndarray or row.dtype != dtype or row.ndim != 1
                    or not row.flags.c_contiguous or not row.flags.aligned or row.size < 52):
                raise ValueError('Expected a contiguous aligned int16 row')
            b, a = int(row[0]), int(row[1])
            if b < 1 or a < 1 or row.size != 52 + 33*b + 36*a:
                raise ValueError('Incompatible PPO row')
            pieces += b
            moves += a
            descriptors.append(row.ctypes.data)
            descriptors.append(row.size)
        if max(pieces, moves) >= 2**30:
            raise ValueError('Oversized PPO table')
        blocks = len(hidden)
        board = np.empty((pieces, 32), np.int16)
        actions = np.empty((moves, 36), np.int16)
        states = np.empty((size+1, STATE), np.int16)
        info = np.empty((size, 6), np.int64)
        indices = np.empty((blocks, self.length), np.int64)
        shapes = np.empty((blocks, 3), np.int64)
        status = _scatter(library)(np.asarray(descriptors, np.uintp), size, np.asarray(lengths, np.uintp),
                                   len(lengths), board, pieces, actions, moves, states, info, indices, shapes, blocks)
        if status != 1:
            raise ValueError('Incompatible PPO row or action index')
        self.board, self.actions, self.states = map(torch.from_numpy, (board, actions, states))
        self.info, self.targets, self.rows = map(torch.from_numpy, (info, targets, indices))
        self.hidden = torch.from_numpy(np.stack(hidden))
        self.shapes = [(b, a, False, n) for b, a, n in shapes.tolist()]
        self.bpos = torch.arange(int(shapes[:, 0].max()), device=self.device)
        self.apos = torch.arange(int(shapes[:, 1].max()), device=self.device)
        self.valid = torch.from_numpy(np.arange(self.length) < shapes[:, 2:3])
