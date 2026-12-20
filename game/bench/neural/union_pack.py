"""Build per-seat, per-group cross-attention tables for the E428 architecture.

Supply an explicit trusted cdylib built from bench/rust/union_pack.rs. The
board has one message hop. Move pointers are direct (no server_context).
"""
import ctypes as ct
from pathlib import Path

import numpy as np


def build(board, actions, info, indices, size, library):
    """Return int32 [origin, slot, visibility] entries and int64 group boundaries.

    Origins are zero-based steps within the group. Board slot i is i, action
    slot j is -1-j. Bit t grants access to step t. Inputs use the contiguous
    Resident layout before shuffling. Response and successor columns are unused.
    """
    if type(size) is not int or size not in (8, 16):
        raise ValueError('Use 8 or 16 steps per group')
    for data, width, dtype in ((board, 32, np.int16), (actions, 36, np.int16),
                               (info, 6, np.int64), (indices, 16, np.int64)):
        if (not isinstance(data, np.ndarray) or data.dtype != dtype or data.ndim != 2
                or data.shape[1] != width or not len(data)
                or not data.flags.c_contiguous or not data.flags.aligned):
            raise ValueError('Invalid Resident input layout')
    if not library or not Path(library).is_file():
        raise ValueError('Expected a local union_pack library')
    if (len(indices) > len(info) or len(info) > indices.size
            or indices.min() < 0 or indices.max() >= len(info)):
        raise ValueError('Invalid block indices')
    # All live rows plus one extra copy for each group wholly inside a
    # repeated short tail. Initialize the Rust slices, including unused space.
    capacity = len(board) + len(actions) - 2
    if size == 8:
        repeated = indices[indices[:, 7] == indices[:, 8], 8]
        extra = info[repeated][:, [1, 3]]
        if (extra < 1).any() or (extra > 32767).any():
            raise ValueError('Invalid short tail')
        capacity += int(extra.sum())
    if not 0 < capacity <= np.iinfo(np.int32).max:
        raise ValueError('Too many entries for the union layout')

    flags = ('C_CONTIGUOUS', 'ALIGNED')
    rows = np.ctypeslib.ndpointer(np.int16, ndim=2, flags=flags)
    schedule = np.ctypeslib.ndpointer(np.int64, ndim=2, flags=flags)
    writable = (*flags, 'WRITEABLE')
    entries = np.zeros((capacity, 3), dtype=np.int32)
    offsets = np.zeros(indices.size//size+1, dtype=np.int64)
    pack = ct.CDLL(str(Path(library).resolve(strict=True))).trace7_union_pack_v1
    pack.argtypes = [rows, ct.c_size_t, rows, ct.c_size_t, schedule, ct.c_size_t,
                     schedule, ct.c_size_t, ct.c_size_t,
                     np.ctypeslib.ndpointer(np.int32, ndim=2, flags=writable), ct.c_size_t,
                     np.ctypeslib.ndpointer(np.int64, ndim=1, flags=writable)]
    pack.restype = ct.c_int64
    count = pack(board, len(board), actions, len(actions), info, len(info), indices,
                 len(indices), size, entries, capacity, offsets)
    if not 0 < count <= capacity or offsets[0] != 0 or offsets[-1] != count or (np.diff(offsets) <= 0).any():
        raise ValueError('Invalid union layout, observation range or local pointer')
    return entries[:count], offsets
