"""Block-local reuse of unlinked version two board rows during resident PPO.

Only the input addresses are cached. Every minibatch still projects the rows
with the current weights. The ordinary dense board retains its local pointers.
To opt in to the Rust staging experiment, set TRACE7_BOARD_LIBRARY to the
explicit path of a trusted local cdylib built from bench/rust/board_pack.rs.
"""
import os
from pathlib import Path

import numpy as np
import torch


def _block(board, sizes, start):
    # A receiver can have the same printed features but a different inbox.
    # Exclude both link endpoints, including indirect hosts and servers.
    links = board[:, 20:22]
    src, field = np.nonzero(links)
    targets = links[src, field]
    ends = np.cumsum(sizes)
    step = np.searchsorted(ends, src, side='right')
    if (targets < 1).any() or (targets > sizes[step]).any():
        raise ValueError('Board pointer leaves its observation')
    dst = ends[step] - sizes[step] + targets - 1
    linked = np.zeros(len(board), dtype=bool)
    linked[src] = linked[dst] = True
    isolated = np.flatnonzero(~linked)
    # All 32 words, including zone, encoded position and counters, must
    # match. Keep first occurrences in board order, independent of sorting.
    keys = board[isolated].view(np.dtype((np.void, board.strides[0]))).ravel()
    _, first, group = np.unique(keys, return_index=True, return_inverse=True)
    representatives = isolated[first]
    keep = linked
    keep[representatives] = True
    inverse = np.cumsum(keep, dtype=np.int32)
    inverse[isolated] = inverse[representatives][group]
    slots = np.flatnonzero(keep)
    # Store a source address and two local one-based link targets instead
    # of a second copy of each retained board row.
    sources = np.zeros((len(slots), 3), dtype=np.int32)
    sources[:, 0] = slots + start
    sources[inverse[src]-1, field+1] = inverse[dst]
    return sources, inverse


def _native(library, board, first, boundaries, sizes):
    import ctypes as ct
    if (not library or not Path(library).is_file() or board.shape != (len(board), 32)
            or not np.array_equal(np.diff(first), sizes)):
        raise ValueError('Invalid TRACE7_BOARD_LIBRARY or resident board')
    # Resolve to a file before loading. Never search the DLL path, and
    # never silently switch back to NumPy on an unsuccessful native run.
    pack = ct.CDLL(str(Path(library).resolve(strict=True))).trace7_board_pack_v1
    array = np.ctypeslib.ndpointer
    flags = ('C_CONTIGUOUS', 'ALIGNED')
    rows = array(np.int16, ndim=2, flags=flags)
    offsets = array(np.int64, ndim=1, flags=flags)
    writable = (*flags, 'WRITEABLE')
    pack.argtypes = [rows, ct.c_size_t, offsets, ct.c_size_t, offsets, ct.c_size_t,
                     array(np.int32, ndim=2, flags=writable), array(np.int32, ndim=1, flags=writable),
                     array(np.int64, ndim=1, flags=writable)]
    pack.restype = ct.c_int64
    sources = np.zeros((len(board), 3), dtype=np.int32)
    inverse = np.zeros(len(board), dtype=np.int32)
    bounds = np.zeros(len(boundaries), dtype=np.int64)
    used = pack(board, len(board), first, len(first)-1, boundaries, len(boundaries)-1,
                sources, inverse, bounds)
    if not 1 < used <= len(board) or bounds[-1] != used:
        raise ValueError('Invalid board layout or pointer leaves its observation')
    return bounds, sources[:used], inverse


class BoardLayout:
    def __init__(self, board, info, indices, device):
        library = os.environ.get('TRACE7_BOARD_LIBRARY')
        if len(board) > np.iinfo(np.int32).max or (library is None and (board[1:, 1] == 0).any()):
            raise ValueError('Expected live rows addressable by int32')
        # Contiguous live observations only. Resident.rows supplies tail
        # repetitions later, pointing to the same final observation.
        boundaries = np.append(indices[:, 0], len(info))
        first = np.append(info[:, 0], len(board))
        if library is not None:
            self.bounds, sources, inverse = _native(library, board, first, boundaries, info[:, 1])
        else:
            parts = [np.zeros((1, 3), dtype=np.int32)]
            inverse = np.zeros(len(board), dtype=np.int32)
            for a, b in zip(boundaries, boundaries[1:]):
                start, end = first[a], first[b]
                block, inverse[start:end] = _block(board[start:end], info[a:b, 1], start)
                parts.append(block)
            self.bounds = np.cumsum([len(p) for p in parts], dtype=np.int64)
            sources = np.concatenate(parts)
        self.sources = torch.from_numpy(sources).to(device)
        self.inverse = torch.from_numpy(inverse).to(device)

    def gather(self, cache, ids, width):
        # The CPU already knows the lengths. Upload one small plan including
        # a leading sentinel for the single all-zero row at packed slot 0.
        ids = np.asarray(ids, dtype=np.int64)
        starts = self.bounds[ids]
        sizes = self.bounds[ids+1] - starts
        ends = np.cumsum(sizes)
        base = ends - sizes
        total = int(ends[-1]) + 1
        if total > np.iinfo(np.int32).max:
            raise ValueError('Packed links exceed int32')
        plan = np.zeros((4, len(ids)+1), dtype=np.int64)
        plan[:, 1:] = ids, ends, starts - base - 1, base
        blocks, ends, shifts, offsets = torch.from_numpy(plan).to(cache.device, non_blocking=True).unbind()
        slot = torch.arange(total, device=cache.device)
        owner = torch.searchsorted(ends, slot)
        src = self.sources.index_select(0, slot + shifts.index_select(0, owner))
        packed = cache.board.index_select(0, src[:, 0].contiguous()).int()
        # Links are one-based in the packed table, counting the dummy.
        # The inverse is zero-based, with 0 reserved for dense padding.
        links = src[:, 1:]
        shift = offsets.index_select(0, owner)[:, None] + 1
        packed[:, 20:22] = torch.where(links > 0, links + shift, 0)
        steps = cache.rows.index_select(0, blocks[1:]).flatten()
        first, n = cache.info.index_select(0, steps)[:, :2].unbind(1)
        col = cache.bpos[:width]
        address = (first[:, None] + col) * (col < n[:, None])
        local = self.inverse.index_select(0, address.flatten()).view(len(ids), -1)
        inverse = torch.where(local > 0, local + offsets[1:, None], 0)
        return packed.unsqueeze(0), inverse.flatten()
