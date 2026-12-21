"""E1051. Replay four complete E1027 updates over stock and delta pipes.

Use -IB delta_bench.py E1027_ATTEMPT under low priority Linux with four
CPUs and CUDA hidden. Both paths retain ordinary PPO history and must
match the original independent TS evidence. The delay is a synthetic
inference floor. This benchmark never selects moves or updates weights.
"""
import argparse
import ctypes as ct
import json
import mmap
import os
from pathlib import Path
import signal
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_results as cache
import owned_linux as owned
from owned_linux import HEADER, MAGIC, U32, LIMIT, digest, require
from span_window import _bind


BASE = Path('.neural/linux-e1048/trace7-sim')
BASE_PIN = 'c88efb86bc4ca2be014abe009d67ff4467616152bd31d7e6708f5d143b5ccaff'
ACTOR = Path('.neural/delta-e1051/trace7-sim')
ACTOR_PIN = '0ace6733e89335f335d35d2e8fdaedcc82bd8d94475c63a3f92beb3c0e1289db'
LIBRARY = Path('.neural/restore-e1051/libpolicy_restore.so')
LIB_PIN = '99fd543ffc644856b92a513281f7754df5b2686c2d40ad9e15857a36c293f627'
batches = _bind(owned.batches, stride=cache)
run = _bind(owned.run, stride=cache)


def verify():
    for path, pin in ((BASE, BASE_PIN), (ACTOR, ACTOR_PIN), (LIBRARY, LIB_PIN), (owned.LIBRARY, owned.PIN)):
        require(path.resolve(strict=True) == path.absolute() and digest(path.read_bytes()) == pin,
                'Changed E1051 inputs')


def decoder():
    verify()
    fn = ct.CDLL(str(LIBRARY.resolve())).restore_delta_v1
    fn.argtypes = [ct.c_void_p, ct.c_size_t, ct.c_void_p, ct.c_size_t, ct.c_size_t,
                   ct.c_uint32, ct.c_uint32, ct.POINTER(ct.c_uint64)]
    fn.restype = ct.c_int32
    return fn


def address(block):
    return ct.addressof(ct.c_char.from_buffer(block))


class Delta:
    """Normalize the private pipe back into owned.Pipe's unmodified wire format."""
    def __init__(self, source, pool, restore):
        self.source, self.pool, self.restore = source, pool, restore
        self.history = (ct.c_uint64 * 864)()
        self.start = self.wire = 0
        self.pending = self.terminal = None

    def read(self, count):
        require(self.pending is None, 'Delta body missing')
        data = self.source.read(count)
        require(len(data) == count, 'Truncated header or final terminals')
        if self.terminal is not None:
            require(count == self.terminal, 'Bad terminal read')
            return data
        require(count == 16, 'Expected header')
        magic, size, n, done = HEADER.unpack(data)
        if not n:
            require(magic == MAGIC and 1 <= done <= 384 and size == 16*done, 'Invalid terminal header')
            self.terminal = size
            return data
        require(magic == MAGIC | 0x80000 and 4 < size <= LIMIT and size % 2 == 0
                and n <= 384 and done <= 384 and n+done <= 432, 'Invalid delta frame')
        expanded, = U32.unpack(self.source.read(4))
        require(size-4 <= expanded <= LIMIT, 'Invalid output length')
        self.wire += size
        self.pending = size-4, expanded, n, done
        return HEADER.pack(MAGIC, expanded, n, done)

    def readinto(self, block):
        require(self.pending is not None, 'Missing delta header')
        size, expanded, n, done = self.pending
        require(block.c_contiguous and block.nbytes == expanded and self.start+expanded <= len(self.pool)
                and address(block) == address(self.pool)+self.start, 'Expected contiguous private history')
        payload = self.source.read(size)
        require(len(payload) == size and self.restore(payload, size, address(self.pool), self.start,
                                                     expanded, n, done, self.history) == 0,
                'Rejected delta body')
        self.start += expanded
        self.pending = None
        return expanded


def trial(path, batch, delta, delay, pool, index, restore):
    def replay(source, sink, pipe, batch, floor):
        stream = Delta(source, pipe.pool, restore) if delta else source
        row = run(stream, sink, pipe, batch, floor)
        if delta:
            require(stream.start == row['bytes'] and stream.terminal, 'Incomplete delta stream')
        row['wire'] = stream.wire if delta else row['bytes']
        return row

    compare = _bind(owned.trial, BINARY=ACTOR if delta else BASE,
                    ACTOR=ACTOR_PIN if delta else BASE_PIN, run=replay)
    result = compare(path, batch, 'owned', delay, pool, index)
    result['mode'] = 'delta' if delta else 'owned'
    return result


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--round', type=int, default=61)
    args = cli.parse_args()
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and len(os.sched_getaffinity(0)) <= 4
            and os.getpriority(os.PRIO_PROCESS, 0) >= 15, 'Use four background CPUs and hide CUDA')
    require(0 <= args.round < 240, 'Bad update')
    signal.signal(signal.SIGALRM, owned.timeout)
    restore, index = decoder(), owned.decoder()
    inputs = batches(args.attempt.absolute(), args.round)
    print(json.dumps(dict(sources=[x[0] for x in inputs], base=BASE_PIN,
                          actor=ACTOR_PIN, decoder=LIB_PIN)), flush=True)
    proofs = {}
    with TemporaryDirectory() as tmp, mmap.mmap(-1, 2 << 30) as pool:
        pool[::4096] = bytes(len(pool)//4096)
        for delay in (0, 5):
            for i, batch in enumerate(inputs):
                path = Path(tmp)/'input.json'
                path.write_bytes(batch[1])
                for delta in (False, True)[::(-1 if (i+delay)%2 else 1)]:
                    row = trial(path, batch, delta, delay, pool, index, restore)
                    proof = {k: row.pop(k) for k in ('packet', 'draws', 'retained')}
                    proof.update({k: row[k] for k in ('frames', 'rows', 'bytes', 'fallback')})
                    require(proofs.setdefault(i, proof) == proof, 'Changed packet, sampling or history')
                    print(json.dumps(dict(tape=i, **row), allow_nan=False), flush=True)
    verify()
    print(json.dumps(dict(proofs=proofs)), flush=True)


if __name__ == '__main__':
    main()
