"""E964 host staging. One whole-update host build while the main thread assigns credit.

The caller owns the collection and must discard on every retry. No device
work or credit is done here before admit(). The prototype uses E917's test
ABI and one immutable E849 descriptor collection per build.
"""
from concurrent.futures import ThreadPoolExecutor
import ctypes as ct
from hashlib import sha256
from pathlib import Path
from time import perf_counter, thread_time

import numpy as np

from descriptor_carry import Frames
from stream_fixture import require
import streaming_resident as stream


class Builder:
    def __init__(self, path, pin):
        path = Path(path).absolute()
        require(path.resolve(strict=True) == path and sha256(path.read_bytes()).hexdigest() == pin,
                'Changed E917 library')
        # CDLL releases the GIL, unlike the ordinary synchronous PyDLL.
        dll = ct.CDLL(str(path))
        ptr, size = ct.c_void_p, ct.c_size_t
        array = np.ctypeslib.ndpointer(np.uintp, ndim=2, flags=('C_CONTIGUOUS', 'ALIGNED'))
        lengths = np.ctypeslib.ndpointer(np.uintp, ndim=1, flags=('C_CONTIGUOUS', 'ALIGNED'))
        self.build = dll.trace7_compact_stream_v1
        self.build.argtypes = [array, size, lengths, size, size, ct.POINTER(stream._View)]
        self.build.restype = ptr
        self.read = dll.trace7_inbox_peaks_v1
        self.read.argtypes = [ptr, ct.POINTER(size)]
        self.read.restype = ct.c_int
        self.free = dll.trace7_compact_free_v1
        self.free.argtypes, self.free.restype = [ptr], None

    def pack(self, frames, lengths):
        start, cpu = perf_counter(), thread_time()
        # Build from E849's original immutable decoder offsets. Only pass
        # addresses into the owned, settled copy. No transport alias.
        meta = np.concatenate([m for _, m, _ in frames])
        deal, seat, start_at, board, action, words = meta.T
        require(((0 <= deal) & (deal < 432)).all() and ((seat == 0) | (seat == 1)).all()
                and (board > 0).all() and (action > 0).all()
                and np.array_equal(words, 52+33*board.astype(np.int64)+36*action.astype(np.int64)),
                'Invalid observation dimensions')
        pieces, moves = int(board.sum()), int(action.sum())
        require(max(pieces, moves) < 2**30-1, 'Oversized layout')
        key = 2*deal+seat
        require(np.array_equal(np.bincount(key, minlength=864), lengths), 'Changed seat lengths')
        order = np.argsort(key, kind='stable')
        bases = np.asarray([block.ctypes.data for block, _, _ in frames], np.uintp)
        counts = [len(rows) for _, _, rows in frames]
        spans = np.repeat([block.size for block, _, _ in frames], counts)
        require((start_at >= 4).all() and (start_at.astype(np.int64)+words <= spans).all(),
                'Descriptor outside its private buffer')
        descriptors = np.empty((len(order), 2), np.uintp)
        descriptors[:, 0] = np.repeat(bases, counts) + start_at.astype(np.uintp)*2
        descriptors[:, 1] = words
        view = stream._View()
        peaks = (ct.c_size_t * 2)()
        handle = self.build(descriptors[order], len(order), np.asarray(lengths, np.uintp), 864, 32, ct.byref(view))
        require(handle, 'Native stage rejected unverified histories')
        try:
            require(self.read(handle, peaks) == 1, 'Missing original maxima')
            return handle, view, list(peaks), pieces, moves, order, perf_counter()-start, thread_time()-cpu
        except BaseException:
            self.free(handle)
            raise


class Flight:
    """One speculative table. Use the context manager even if verification fails."""
    def __init__(self, builder):
        self.builder = builder
        self.future = self.frames = self.pool = None
        self.closed = False
        self.timing = {}

    def __enter__(self):
        require(self.pool is None and not self.closed, 'Repeated flight')
        self.pool = ThreadPoolExecutor(max_workers=1)
        return self

    def submit(self, storage, results, histories):
        require(self.pool and not self.closed and self.future is None and type(storage) is Frames
                and storage.frames and len(histories) == 864 and len(results) == 432
                and np.dtype(np.uintp).itemsize == 8, 'Expected one whole primary')
        start = perf_counter()
        lengths = [len(h) for h in histories]
        require(min(lengths) and sum(lengths) < 2**30, 'Invalid history lengths')
        for i, result in enumerate(results):
            require(result['i'] == i and result['winner'] in ('corp', 'runner')
                    and all(histories[2*i+s][-1][0][3] == (1 if result['winner'] == side else -1)
                            for s, side in enumerate(('corp', 'runner'))), 'Unsettled primary')
        self.frames = tuple(storage.frames)
        for block, meta, rows in self.frames:
            require(block.dtype == np.int16 and block.ndim == 1 and block.flags.c_contiguous
                    and block.flags.owndata and block.flags.aligned and meta.dtype == np.int32
                    and meta.shape == (len(rows), 6) and not meta.flags.writeable, 'Invalid retained frame')
            block.flags.writeable = False
            for row in rows:
                row.flags.writeable = False
        self.lengths = lengths
        self.future = self.pool.submit(self.builder.pack, self.frames, lengths)
        self.timing['submit_s'] = perf_counter()-start

    def admit(self, sequences, spec, *, verified, device='cpu'):
        require(self.future is not None and not self.closed and verified is True, 'No verified primary')
        start = perf_counter()
        try:
            require(spec.get('version') == 2 and stream.STATE == 48
                    and spec.get('dimensions') == dict(state=48, board=32, actions=36)
                    and [len(s.rows) for s in sequences] == self.lengths
                    and len({id(s) for s in sequences}) == 864, 'Changed seat layout')
            _, view, peaks, pieces, moves, order, wall, cpu = self.future.result()
            self.timing.update(join_s=perf_counter()-start, worker_s=wall, worker_cpu_s=cpu)
            retained = [r for _, _, rows in self.frames for r in rows]
            credited = (r for s in sequences for r in s.rows)
            require(all(retained[j] is r for j, r in zip(order.tolist(), credited, strict=True)),
                    'Replaced or reordered trajectory')
            # _Layout performs synchronous owning copies before discard.
            cache = stream._Cache(sequences, device, self.lengths)
            cache.ordered_peaks = peaks
            return stream._Layout(cache, view, len(order), pieces, moves)
        finally:
            self.discard()

    def discard(self):
        """Drain before dropping references. Any repair must use ordinary fresh staging."""
        if not self.closed:
            self.closed = True
            try:
                if self.pool is not None:
                    self.pool.shutdown(wait=True)
                # A failed pack already released its handle. Admission raises
                # from result(), but a discarded speculation must not mask
                # a referee error or prevent a clean ordinary replay.
                if self.future is not None and not self.future.cancelled() and self.future.exception() is None:
                    self.builder.free(self.future.result()[0])
            finally:
                self.frames = self.future = self.pool = None

    def __exit__(self, *args):
        self.discard()
