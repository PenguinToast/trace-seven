"""E854. Prepare compact PPO input as games finish, outside the live training process.

Run from game/ with the CPU training Python and CUDA hidden. Use the two
E849 archives and the simulator accepted in E852. No network or weight load.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import ctypes as ct
import gc
from hashlib import sha256
import json
from pathlib import Path
import sys
from time import perf_counter, process_time, sleep
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_replay
import descriptor_stage as baseline
from descriptor_carry import Frames
import frontier_results
import heads_replicates
import native
import published_window
from stream_epoch import peaks
from stream_fixture import checked, require
import streaming_resident as stream


ACTOR = Path('.neural/lookahead-e852/stock.exe')
LIB = Path('.neural/completed-e854/completed_stream.dll')


def capture(attempt, arm):
    """Authenticate the actual inputs, actions and finished games before timing."""
    slot = 'ab'.index(arm)
    checked(LIB, 'b3051681fbd26aa42064e4e559f581f24673b5cad3a899dea28bd11ec374bc33')
    checked(ACTOR, 'ddc893cc2adf3700295f0dbeea8b53409e9dcd346643d458e5b724760ea9b9ba')
    checked(baseline.INDEX, '40e2c3c5345b3fc9335a6cdecd901dbd1bd18098f424e1c5d5d6bd184ca3f210')
    checked(stream.LIBRARY, 'a8efb3d47952ea4c9c9920dd8ea3ee4f799ee5f7907ad838d59bbf9f74eef880')
    study = frontier_results.protocol()
    jobs, _ = heads_replicates.plan(attempt.parent, study=study)
    job = jobs[slot]
    files, manifest, digest = published_window.read(attempt, job)
    stem = f'lane{slot}/{4+slot:04d}'
    require(manifest['terminal'] and manifest['markers'][stem] ==
            sha256(files[stem+'.ready.json']).hexdigest(), 'Changed E849 terminal')
    task = curve_replay._task(ACTOR, job['name'], stem, files)
    del files
    moves, audit = map(json.loads, task[-2:])
    require(not audit['replayed'] and not audit['disputed'], 'Use the accepted primary only')
    frames = []
    verify = curve_replay.check_frames
    decoder = baseline.Index(baseline.INDEX, 432, 384)
    rng = np.random.default_rng(8)
    cursors = list(map(iter, moves))

    def observe(pipe, replies, *args):
        class Capture:
            header = None

            def read(self, n):
                buf = pipe.read(n)
                if self.header is None:
                    self.header = buf
                    return buf
                header, self.header = self.header, None
                _, _, size, count = baseline.HEADER.unpack(header)
                finished = np.frombuffer(buf, '<u4', count*4).reshape(-1, 4)[:, 0].tolist()
                entries = decoder.rows(header, buf).copy() if size else np.empty((0, 8), np.int32)
                entries[:, 2] -= 8*count
                seats = [(i, native.SEATS[s]) for i, s in entries[:, :2].tolist()]
                chosen = [next(cursors[i]) for i, _ in seats]
                width = int(entries[:, 4].max(initial=0))
                output = rng.uniform(-1., 0., (size, width+193)).astype(np.float32)
                frames.append((finished, memoryview(buf)[16*count:], entries, seats, chosen, output, width))
                return buf

        return verify(Capture(), replies, *args)

    with patch.object(curve_replay, 'check_frames', observe):
        curve_replay.replay(task)
    require(all(next(it, None) is None for it in cursors), 'Unused replies')
    results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
               for r in audit['checked']]
    print(json.dumps(dict(archive=digest, stem=stem, library=sha256(LIB.read_bytes()).hexdigest(),
                          frames=len(frames), rows=sum(len(f[3]) for f in frames))), flush=True)
    return frames, results


class Completed:
    """One bounded worker, one owned handle per deal. No borrowed row survives a build."""
    def __init__(self):
        # CDLL releases the GIL. The worker may only consume the inactive seat buffers.
        lib = ct.CDLL(str(LIB.resolve(strict=True)))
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
        seats = tuple(tuple(item[0] for item in histories[deal, s]) for s in native.SEATS)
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

    def stage(self, sequences):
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
            lengths = [len(s.rows) for s in sequences]
            cache = stream._Cache(sequences, 'cpu', lengths)
            layout = stream._Layout(cache, view, sum(lengths), view.pieces, view.moves)
            return layout, np.max(maxima, axis=0).tolist()
        finally:
            self.free(owner)


def trial(frames, results, overlap, delay):
    gc.collect()
    start, cpu = perf_counter(), process_time()
    completed = Completed() if overlap else None
    storage = Frames()
    pending = {}
    try:
        for done, data, meta, seats, moves, output, width in frames:
            for i in done:
                for side in native.SEATS:
                    pending[i, side][-1][0][3] = 1 if results[i]['winner'] == side else -1
                if completed:
                    completed.submit(i, pending)
            if seats:
                rows = storage.retain(data, meta)
                baseline._record(pending, seats, rows, moves, output.copy(), width, False)
                if delay:
                    sleep(delay)
        histories = [pending[k] for k in sorted(pending)]
        recorded = perf_counter()
        ready = sum(j.done() for j, _ in completed.jobs.values()) if completed else None
        seqs, masks, rollout, behavior, count, _ = native._prepare_credit(results, histories, 432, False, None)
        require(not masks, 'Unexpected supervision')
        credited = perf_counter()
        if completed:
            layout, maximum = completed.stage(seqs)
        else:
            layout = storage.stage(seqs, baseline.SPEC, 'cpu', stream.LIBRARY)
            maximum = peaks(seqs)
    finally:
        if completed:
            completed.close()
    stop = perf_counter()
    timing = dict(record=recorded-start, credit=credited-recorded, stage=stop-credited,
                  total=stop-start, cpu=process_time()-cpu, ready=ready)
    proof = dict(tables=baseline.fingerprint(layout), peaks=maximum, choices=count,
                 rollout=rollout.hexdigest(), behavior=behavior.hexdigest())
    return proof, timing


def main(attempt, arm, delay):
    torch.set_num_threads(1)
    require(not torch.cuda.is_available() and 0 <= delay <= 20, 'CPU comparison only')
    frames, results = capture(attempt, arm)
    first = None
    for code in ('abba' if arm == 'a' else 'baab'):
        proof, timing = trial(frames, results, code == 'b', delay / 1000)
        first = first or proof
        require(first == proof, 'Changed complete PPO inputs')
        print(json.dumps(dict(arm=arm, delay_ms=delay, mode='carry' if code == 'a' else 'overlap',
                              proof=proof, **timing)), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('arm', choices=('a', 'b'))
    cli.add_argument('--delay-ms', type=float, default=5.)
    args = cli.parse_args()
    main(args.attempt.resolve(strict=True), args.arm, args.delay_ms)
