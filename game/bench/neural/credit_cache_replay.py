"""E1014. Interleave the E991 builder and its private cache on archived updates.

From the operator game directory, Ubuntu 24.04 WSL, CUDA_VISIBLE_DEVICES=-1:
nice -n 15 taskset -c 12-15 python3 -IB SCRIPT E900_ATTEMPT --round 201
Measure the C ABI alone, then contend with the exact rollout hash from
native._prepare_credit. No policy outputs, GAE, live audit, CUDA or PPO.
"""
from array import array
from concurrent.futures import ThreadPoolExecutor
import argparse
import ctypes as ct
from hashlib import sha256
import json
import mmap
from pathlib import Path
import signal
import statistics
import sys
from tempfile import TemporaryDirectory
from time import perf_counter, thread_time
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import credit_cache as cache
from credit_cache import base, require
import mapped_transport as tapes
import owned_linux as actor


def inputs(attempt, index):
    rollout = {}
    original = tapes.promotion.inputs

    def remember(job, stem, marker, files, *args, **kwargs):
        verified = original(job, stem, marker, files, *args, **kwargs)
        logs = json.loads(files[stem+'.ready.json'])['log']
        rollout[marker], = (row['rollout_sha256'] for row in logs if 'rollout_sha256' in row)
        return verified

    with patch.object(tapes.promotion, 'inputs', remember):
        batches = tapes.batches(attempt.absolute(), index)
    return [(batch, rollout[batch[0]['marker']]) for batch in batches]


class Rows:
    """Retain exactly the settled actor bytes, in original per-seat order."""
    def __init__(self, batch, expected, pool):
        seats = [[] for _ in range(864)]
        origin = ct.addressof(ct.c_char.from_buffer(pool))
        pack = actor.Pipe.pack

        def observe(pipe):
            packet, data, rows = pack(pipe)
            body = pipe.offset-len(pipe.body)+pipe.skip
            for deal, seat, pos, _, _, words, _, _ in rows:
                start = body+2*pos
                require(body <= start < start+2*words <= pipe.offset, 'Descriptor escaped frame')
                seats[2*deal+seat].append((origin+start, words))
            return packet, data, rows

        with TemporaryDirectory() as temp, patch.object(actor.Pipe, 'pack', observe):
            path = Path(temp)/'workload.json'
            path.write_bytes(batch[1])
            captured = actor.trial(path, batch, 'owned', 0, pool, actor.decoder())
        self.n = captured['rows']
        self.pool = pool
        self.lengths = (ct.c_size_t*len(seats))(*map(len, seats))
        require(min(self.lengths) > 0 and sum(self.lengths) == self.n, 'Missing seat')
        self.descriptors = array('Q', (x for seat in seats for row in seat for x in row))
        require(self.descriptors.itemsize == ct.sizeof(ct.c_size_t) == 8, 'Unexpected host ABI')
        self.views = [memoryview(pool)[p-origin:p-origin+2*n] for seat in seats for p, n in seat]
        results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
                   for r in batch[3]]
        self.pieces = sum(int.from_bytes(v[:2], 'little') for v in self.views)
        self.moves = sum(int.from_bytes(v[2:4], 'little') for v in self.views)
        self.prefix = json.dumps(results, sort_keys=True).encode()
        self.expected = expected
        self.verify()

    def verify(self):
        h = sha256(self.prefix)
        for view in self.views:
            h.update(view)
        require(h.hexdigest() == self.expected, 'Different observations, choices, rewards or seat ordering')


class Library:
    def __init__(self, path):
        lib = ct.CDLL(str(path.resolve(strict=True)))
        size, ptr = ct.c_size_t, ct.c_void_p
        self.stage = lib.trace7_compact_stream_v1
        self.stage.argtypes = [ptr, size, ptr, size, size, ct.POINTER(base.View)]
        self.stage.restype = ptr
        self.read = lib.trace7_inbox_peaks_v1
        self.read.argtypes, self.read.restype = [ptr, ct.POINTER(size)], ct.c_int
        self.free = lib.trace7_compact_free_v1
        self.free.argtypes, self.free.restype = [ptr], None

    def build(self, rows):
        peaks = (ct.c_size_t*2)()
        view = base.View()
        cpu, start = thread_time(), perf_counter()
        handle = self.stage(rows.descriptors.buffer_info()[0], rows.n, rows.lengths, 864, 32, ct.byref(view))
        require(handle, 'Builder rejected valid tape')
        try:
            require(self.read(handle, peaks) == 1, 'Lost peaks')
            return handle, view, list(peaks), perf_counter()-start, thread_time()-cpu
        except BaseException:
            self.free(handle)
            raise


def tables(view, rows):
    blocks, pieces, moves, options, edges = (getattr(view, k) for k in base.COUNTS)
    n = rows.n
    require(blocks == sum((s+15)//16 for s in rows.lengths)
            and 0 < pieces <= rows.pieces
            and 0 < options <= moves == rows.moves
            and 0 <= edges <= 2*rows.pieces,
            'Invalid output geometry')
    lengths = (64*(1+pieces+n), 72*(1+moves), 96*(1+n), 48*n, 128*blocks, 24*blocks,
               8*(1+pieces), 16*(1+options), 12*(1+edges), 4*n, 4*(1+moves), 12*(1+blocks))
    return {name: ct.string_at(getattr(view, name), size)
            for name, size in zip(base.TABLES, lengths, strict=True)}


def trial(lib, rows, pool, gold):
    start = perf_counter()
    hash_cpu = 0.
    if pool is None:
        result = lib.build(rows)
    else:
        worker = pool.submit(lib.build, rows)
        try:
            cpu = thread_time()
            rows.verify()
            hash_cpu = thread_time()-cpu
        except BaseException:
            lib.free(worker.result()[0])
            raise
        result = worker.result()
    handle, view, peaks, build, cpu = result
    try:
        times = dict(build=build, wall=perf_counter()-start, cpu=cpu, hash_cpu=hash_cpu)
        # Deliberately untimed. Comparing all bytes catches stale interned
        # ids even when row counts, shapes and maxima happen to agree.
        data = (peaks, tables(view, rows))
        require(gold is None or data == gold, 'Different tables or maxima')
        return times, gold or data
    finally:
        lib.free(handle)


def benchmark(batch, expected, bank, i, libs):
    rows = Rows(batch, expected, bank)
    _, gold = trial(libs['A'], rows, None, None)
    trial(libs['B'], rows, None, gold)
    print(json.dumps(dict(tape=i, **batch[0], board_entries=rows.pieces, rollout=expected, peaks=gold[0],
                          tables=sha256(b''.join(gold[1].values())).hexdigest())), flush=True)
    records = []
    with ThreadPoolExecutor(max_workers=1) as pool:
        pool.submit(thread_time).result()
        for concurrent in (False, True):
            order = 'ABBA' if bool(i % 2) == concurrent else 'BAAB'
            for arm in order:
                times, _ = trial(libs[arm], rows, pool if concurrent else None, gold)
                result = dict(tape=i, concurrent=concurrent, arm=arm, **times)
                records.append(result)
                print(json.dumps(result), flush=True)
    rows.verify()
    return records


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--round', type=int, default=201)
    args = cli.parse_args()
    cache.limits()
    require(0 <= args.round < 240, 'Bad archived cursor')
    signal.signal(signal.SIGALRM, tapes.timeout)
    libs = {arm: Library(p) for arm, p in zip('AB', cache.libraries(), strict=True)}
    records = []
    with mmap.mmap(-1, 1536 << 20) as bank:
        bank[::4096] = bytes(len(bank)//4096)
        for i, (batch, expected) in enumerate(inputs(args.attempt, args.round)):
            records.extend(benchmark(batch, expected, bank, i, libs))
    cache.libraries()
    for concurrent in (False, True):
        for arm in 'AB':
            section = [r for r in records if r['arm'] == arm and r['concurrent'] == concurrent]
            means = {k: statistics.mean(r[k] for r in section) for k in ('build', 'wall', 'cpu', 'hash_cpu')}
            print(json.dumps(dict(means=means, concurrent=concurrent, arm=arm, n=len(section))))


if __name__ == '__main__':
    main()
