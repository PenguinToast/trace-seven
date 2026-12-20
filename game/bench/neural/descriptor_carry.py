"""E849. Own exactly one indexed primary until final credited input staging.

The policy, wire and GPU staging buffers cannot refer to these mutable
copies. A TS replacement discards every descriptor, including the ones
for accepted deals. The regular E841 stream builder takes that update.
"""
from contextlib import contextmanager
import ctypes as ct
from unittest.mock import patch

import numpy as np

from compact_packet import HEADER
from stream_fixture import require
import streaming_resident as stream


class Frames:
    """Keep private writable observations separate from all transport buffers.

    Only the Rust decoder supplies offsets. A replacement or changed trajectory
    invalidates this whole table. Repaired updates use ordinary staging.
    """
    def __init__(self):
        self.frames = []

    def retain(self, data, entries):
        require(entries.dtype == np.int32 and entries.ndim == 2 and entries.shape[1] == 8
                and 0 < len(entries) <= 384 and len(data) <= 2**29, 'Invalid descriptor frame')
        block = np.frombuffer(data, dtype='<i2').copy()
        # The decoder's table is reused at the next receive. Own a copy now.
        meta = entries[:, :6].copy()
        meta.flags.writeable = False
        starts = meta[:, 2]
        ends = starts.astype(np.int64) + meta[:, 5]
        require(starts[0] == 4 and ends[-1] == len(block) and (meta[:, 5] >= 52).all()
                and np.array_equal(starts[1:], ends[:-1]+4), 'Invalid packed ranges')
        rows = [block[p:q] for p, q in zip(starts.tolist(), ends.tolist(), strict=True)]
        self.frames.append((block, meta, rows))
        return rows

    def stage(self, sequences, spec, device, library):
        dims = spec.get('dimensions', {})
        require(spec.get('version') == 2 and stream.STATE == 48 and np.dtype(np.uintp).itemsize == 8
                and (dims.get('state'), dims.get('board'), dims.get('actions')) == (48, 32, 36)
                and len({id(s) for s in sequences}) == len(sequences) == 864 and self.frames,
                'Expected ordinary compact histories')
        # Reconstruct (deal, seat, time) order using the same stable keys
        # as arena.play. Pointers exist only for the duration of this call.
        meta = np.concatenate([m for _, m, _ in self.frames])
        order = np.argsort(2*meta[:, 0]+meta[:, 1], kind='stable')
        retained = [row for _, _, rows in self.frames for row in rows]
        credited = (r for seq in sequences for r in seq.rows)
        require(all(retained[j] is r for j, r in zip(order.tolist(), credited, strict=True)),
                'Replaced or reordered trajectory')
        descriptors = np.empty((len(order), 2), dtype=np.uintp)
        bases = [block.ctypes.data for block, _, _ in self.frames]
        counts = [len(rows) for _, _, rows in self.frames]
        descriptors[:, 0] = np.repeat(np.asarray(bases, np.uintp), counts)
        descriptors[:, 0] += meta[:, 2].astype(np.uintp)*2
        descriptors[:, 1] = meta[:, 5]
        lengths = [len(s.rows) for s in sequences]
        pieces, moves = map(int, meta[:, 3:5].sum(axis=0))
        require(len(sequences) == 864 and min(lengths) > 0 and max(pieces, moves) < 2**30-1,
                'Unexpected rollout geometry')
        cache = stream._Cache(sequences, device, lengths)
        run, free = stream._bindings(library)
        view = stream._View()
        handle = run(descriptors[order], len(order), np.asarray(lengths, np.uintp),
                     len(lengths), 32, ct.byref(view))
        require(handle, 'Native staging rejected descriptor input')
        try:
            return stream._Layout(cache, view, len(order), pieces, moves)
        finally:
            free(handle)


class Update:
    """One process-local collector and its subsequent learning admission."""
    def __init__(self, carry):
        self.storage = Frames() if carry else None
        self.pending = None
        self.staged = False
        self.receipt = dict(carry=carry, fallback=False, frames=0, rows=0)

    @contextmanager
    def collect(self):
        import arena
        import stock_upload

        if self.storage is None:
            yield
            return
        base = stock_upload.Primary.requests

        def receive(actor, driver, header, body, n):
            require(self.pending is None and not self.staged, 'Overlapping frames')
            batch = base(actor, driver, header, body, n)
            # Hook.stage already made these offsets relative to the first
            # nonterminal byte. Both references expire at the next receive.
            data = memoryview(body)[16*HEADER.unpack(header)[3]:]
            self.pending = data, actor.index.buf[:n]
            return batch

        def retain(batch):
            # Primary.consume already checked every row identity in order.
            require(self.pending is not None and len(batch) == len(self.pending[1]), 'Missing frame')
            rows = self.storage.retain(*self.pending)
            self.pending = None
            self.receipt['frames'] += 1
            self.receipt['rows'] += len(rows)
            return rows

        require(arena.descriptor_rows is None, 'Nested collector')
        with patch.object(stock_upload.Primary, 'requests', receive), patch.object(arena, 'descriptor_rows', retain):
            yield
        require(self.pending is None and self.receipt['frames'] > 0, 'Incomplete collection')

    def repair(self):
        require(not self.staged and self.pending is None, 'Unexpected repair')
        self.storage = None
        self.receipt['fallback'] = self.receipt['carry']

    def stage(self, ordinary, sequences, spec, device, library):
        require(not self.staged and self.pending is None, 'Incomplete or repeated staging')
        if self.storage is None:
            layout = ordinary(sequences, spec, device, library)
        else:
            layout = self.storage.stage(sequences, spec, device, library)
            self.storage = None
        self.staged = True
        return layout
