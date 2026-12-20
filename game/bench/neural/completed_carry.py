"""E856. Speculatively pack completed games while the actor continues.

One worker only sees owned, retired histories. Training targets and policy
state are assembled on the learner thread after the independent referee
has admitted the full update. A replay invalidates every speculative shard.
"""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import ctypes as ct
from hashlib import sha256
from pathlib import Path
from unittest.mock import patch

import numpy as np

import descriptor_carry
from stream_fixture import require
import streaming_resident as stream


LINUX = 'bad46bf2465e10ef58b61b17ef44fb4a55f3c1c9cf19a53858a2248115f5a403'
WINDOWS = 'b3051681fbd26aa42064e4e559f581f24673b5cad3a899dea28bd11ec374bc33'


class Completed:
    """One bounded worker, one owned handle per deal. No borrowed row survives a build."""
    def __init__(self, library):
        # CDLL releases the GIL. The worker may only consume the inactive seat buffers.
        path = Path(library).absolute()
        self.pin = WINDOWS if path.suffix == '.dll' else LINUX
        require(path == path.resolve(strict=True) and sha256(path.read_bytes()).hexdigest() == self.pin,
                'Changed completed-game library')
        lib = ct.CDLL(str(path))
        ptr, size = ct.c_void_p, ct.c_size_t
        array = np.ctypeslib.ndpointer(np.uintp, flags=('C_CONTIGUOUS', 'ALIGNED'))
        self.build = lib.trace7_completed_build_v1
        self.build.argtypes = [array, size, array, size, array]
        self.build.restype = ptr
        self.join = lib.trace7_completed_join_v1
        self.join.argtypes = [array, size, ct.POINTER(stream._View)]
        self.join.restype = ptr
        self.free = lib.trace7_compact_free_v1
        self.free.argtypes = [ptr]
        self.free.restype = None
        self.pool = ThreadPoolExecutor(1)
        self.jobs = {}
        self.owned = []

    def close(self):
        self.pool.shutdown(wait=True)
        # Futures retain raw handles. Invalidate them before freeing the shards.
        self.jobs.clear()
        for handle in self.owned:
            self.free(handle)
        self.owned.clear()

    def submit(self, deal, histories):
        require(type(deal) is int and 0 <= deal < 432 and deal not in self.jobs,
                'Duplicate or out-of-range terminal')
        seats = tuple(tuple(item[0] for item in histories[deal, s]) for s in ('corp', 'runner'))
        require(all(seats) and sorted(int(s[-1][3]) for s in seats) == [-1, 1],
                'Missing or inconsistent final rewards')
        self.jobs[deal] = (self.pool.submit(self._pack, seats), seats)

    def _pack(self, seats):
        lengths = np.array([len(s) for s in seats], dtype=np.uintp)
        pointers = []
        for seat in seats:
            for row in seat:
                require(type(row) is np.ndarray and row.ndim == 1 and row.dtype == np.int16
                        and row.flags.c_contiguous and row.flags.aligned and row.size >= 52,
                        'Invalid completed observation')
                row.flags.writeable = False
                pointers.append((row.ctypes.data, row.size))
        require(lengths.min() > 0, 'Missing seat history')
        peak = np.zeros(2, np.uintp)
        handle = self.build(np.array(pointers, dtype=np.uintp), len(pointers), lengths, 2, peak)
        require(handle, 'Rejected completed histories')
        self.owned.append(handle)
        return handle, peak

    def stage(self, sequences, device='cpu'):
        # A trainer must call this only after referee admission. A repair
        # discards the complete set via close() and uses ordinary staging.
        require(len(self.jobs) == 432 and len(sequences) == 864, 'Incomplete update')
        handles, maxima = [], []
        for deal in range(432):
            task, seats = self.jobs[deal]
            for i, rows in enumerate(seats):
                require(all(a is b for a, b in zip(rows, sequences[2*deal+i].rows, strict=True)),
                        'Replaced or reordered history')
            handle, peak = task.result()
            handles.append(handle)
            maxima.append(peak)
        view = stream._View()
        owner = self.join(np.asarray(handles, np.uintp), len(handles), ct.byref(view))
        require(owner, 'Rejected completed tables')
        try:
            # The join owns a separate copy. Release all per-game memory
            # before transferring the joined tables to the learner.
            self.close()
            lengths = [len(s.rows) for s in sequences]
            cache = stream._Cache(sequences, device, lengths)
            layout = stream._Layout(cache, view, sum(lengths), view.pieces, view.moves)
            return layout, np.max(maxima, axis=0).tolist()
        finally:
            self.free(owner)


class Update(descriptor_carry.Update):
    """Use alongside the existing descriptor control in a sealed worker."""

    def __init__(self, library):
        super().__init__(True)
        self.pack = Completed(library)
        self.proof = dict(library=self.pack.pin, submitted=0, ready=0, joined=False)
        self.retired = False

    def close(self):
        if self.pack is not None:
            self.pack.close()
            self.pack = None

    def complete(self, deal, histories):
        require(self.pack is not None and not self.retired, 'Late completion')
        self.pack.submit(deal, histories)
        self.proof['submitted'] += 1

    def finished(self):
        require(self.pack is not None and not self.retired, 'Repeated collection')
        self.proof['ready'] = sum(job.done() for job, _ in self.pack.jobs.values())
        self.retired = True

    @contextmanager
    def collect(self):
        import arena
        require(arena.descriptor_done is None, 'Nested terminal collector')
        try:
            with super().collect(), patch.object(arena, 'descriptor_done', self.complete):
                yield
            self.finished()
        except BaseException:
            self.close()
            raise

    def repair(self):
        self.close()
        super().repair()

    def stage(self, ordinary, sequences, spec, device, library):
        require(self.retired and not self.staged and self.pending is None,
                'Premature or repeated staging')
        if self.receipt['fallback']:
            require(self.pack is None and self.storage is None, 'Retained provisional data')
            return super().stage(ordinary, sequences, spec, device, library)
        try:
            require(self.pack is not None and spec.get('version') == 2 and stream.STATE == 48
                    and spec.get('dimensions') == dict(state=48, board=32, actions=36)
                    and len({id(s) for s in sequences}) == len(sequences) == 864
                    and self.receipt['rows'] == sum(len(s.rows) for s in sequences),
                    'Expected a complete compact v2 primary')
            layout, peak = self.pack.stage(sequences, device)
            layout.cache.ordered_peaks = peak
            self.storage = None
            self.proof['joined'] = self.staged = True
            return layout
        finally:
            self.close()
