"""E1003. Time four actor-to-packet paths against the same sealed E900 tapes.

Linux CPU replay only. From operator game/ run with CUDA hidden, nice 15,
taskset -c 12-15 and Python 3.12 -IB PATH/owned_linux.py E900_ATTEMPT.
Each pass uses one Python actor thread plus three Rust threads. No weights.
"""
from array import array
import argparse
import ctypes as ct
from hashlib import sha256
import json
import mmap
import os
from pathlib import Path
import random
import signal
from struct import Struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter, sleep, thread_time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from mapped_transport import HEADER, MAGIC, ORDERS, batches, digest, require, stride, timeout

BINARY = Path('.neural/linux-e979/trace7-sim')
ACTOR = 'bf19e245303c1623d1e8f5353ee16790c75f6414e307941f79e673179b1fb302'
LIBRARY = Path('.neural/offset-linux-e829/linux-a/libframe_offsets.so')
PIN = '1a780cb0d4cfff8008eba0bf5d09c8eb567d10ae8aa737346d71b2c774c88d0f'
METHODS = dict(a='ordinary', b='deferred', c='owned', d='packet')
ROW = Struct('<8i')
U32 = Struct('<I')
WORD = Struct('<h')
LIMIT = 16 << 20
SEATS = ('corp', 'runner')


def decoder():
    require(sys.byteorder == 'little' and array('i').itemsize == 4
            and LIBRARY.resolve(strict=True) == LIBRARY.absolute()
            and digest(LIBRARY.read_bytes()) == PIN, 'Unexpected decoder')
    fn = ct.CDLL(str(LIBRARY.resolve())).frame_offsets_v1
    fn.argtypes = [ct.c_char_p, ct.c_size_t, ct.c_uint32, ct.c_uint32, ct.c_uint32, ct.c_void_p, ct.c_uint32]
    fn.restype = ct.c_int32
    return fn


class Pipe:
    """Own storage until the last consumer, and reuse only the upload slot.

    Keep the terminal prefix contiguous for the original Rust decoder. In
    packet mode the GPU prefix reclaims its bytes *after* terminal handling.
    A graph could then read this slot while its body is hashed and retained.
    A real GPU adapter must await the upload before releasing the slot.
    """
    def __init__(self, mode, pool, decode):
        require(mode in METHODS.values(), 'Unknown actor path')
        self.mode, self.pool, self.decode = mode, memoryview(pool), decode
        self.slot = memoryview(bytearray(LIMIT))
        self.index = array('i', [0]) * (384*8)
        self.offset = 0
        self.frames = []
        self.phase = 'idle'

    def read(self, source, size, n, done):
        require(self.phase == 'idle' and 0 < n <= 384 and 0 <= done <= 384 and n+done <= 432
                and 16*done < size <= LIMIT and size % 2 == 0, 'Invalid frame geometry or busy slot')
        self.phase = 'reading'
        self.n, self.skip, self.prefix = n, 16*done, 4+n*ROW.size
        # A large wave of terminals can exceed the next packet's prefix.
        pad = max(0, (self.skip-self.prefix+63)//64*64)
        dst = pad+self.prefix
        require(dst+size-self.skip <= len(self.slot) and self.offset+size <= len(self.pool), 'Capacity exhausted')
        self.private = self.pool[self.offset:self.offset+size]
        self.offset += size
        self.target = self.slot[pad:dst+size-self.skip]
        if self.mode in ('ordinary', 'deferred'):
            block = source.read(size)
            require(len(block) == size, 'Short ordinary read')
            self.address = block
        else:
            block = self.private if self.mode == 'owned' else self.slot[dst-self.skip:dst+size-self.skip]
            require(source.readinto(block) == size, 'Short direct read')
            self.address = ct.c_char_p(ct.addressof(ct.c_char.from_buffer(block)))
        self.body = memoryview(block).toreadonly()
        self.phase = 'received'
        return self.body[:self.skip]

    def pack(self):
        require(self.phase == 'received', 'Missing terminal processing or reused frame')
        self.phase = 'packing'
        require(self.decode(self.address, len(self.body), self.n, self.skip//16,
                            432, self.index.buffer_info()[0], 384) == self.n, 'Rejected compact frame')
        if self.skip:
            for i in range(2, 8*self.n, 8):
                self.index[i] -= self.skip//2
        data = self.body[self.skip:]
        U32.pack_into(self.target, 0, self.n)
        self.target[4:self.prefix] = memoryview(self.index).cast('B')[:self.prefix-4]
        if self.mode != 'packet':
            self.target[self.prefix:] = data
        self.phase = 'packed'
        return self.target.toreadonly(), data, list(ROW.iter_unpack(self.target[4:self.prefix]))

    def retain(self):
        require(self.phase == 'packed', 'Cannot retain or repeat an unverified body')
        if self.mode != 'owned':
            self.private[self.skip:] = self.body[self.skip:]
        rows = self.private[self.skip:]
        self.frames.append(rows)
        self.phase = 'held'
        return rows

    def release(self):
        require(self.phase == 'held', 'Upload or history still pending')
        self.phase = 'idle'
        del self.body, self.private, self.target, self.address

    def proof(self):
        require(self.phase == 'idle' and self.frames, 'Incomplete actor')
        h = sha256()
        for block in self.frames:
            h.update(U32.pack(len(block)))
            h.update(block)
        return h.hexdigest()


def seats(keys, streams, policy, seed):
    for i, side in keys:
        if (i, side) not in streams:
            streams[i, side] = random.Random(json.dumps([policy, seed, i, side]))


def fallback_key(n, b, a):
    # E900 inference.bucket(..., compact=True) for the 384-lane actor.
    if b <= 160 and a <= 32:
        return next(k for k in (1, 4, 8, 16, 32, 64, 96, 128, 192, 256, 384) if n <= k), 160, 32
    if b <= 192 and a <= 64:
        return next(k for k in (16, 64, 128, 192, 256, 384) if n <= k), 192, 64
    return None


def requests(data, rows):
    return [dict(i=i, side=SEATS[s], pilot='net', row=data[2*p:2*(p+length)])
            for i, s, p, _, _, length, _, _ in rows]


def run(source, sink, pipe, batch, floor):
    info, work, choices, checked = batch
    lane = int(info['key'][4])
    seed = json.loads(work)['seed']
    policy = stride.SEEDS[info['job']][lane]
    require(len(checked) == len(choices) == 432, 'Expected one complete update')
    packet_proof, draw_proof = sha256(), sha256()
    hashes = [sha256() for _ in checked]
    at = [0]*432
    streams, last, active, buckets = {}, {}, set(), set()
    started = completed = count = fallback = 0
    header_s = read_s = pack_s = route_s = hash_s = retain_s = draws_s = wait_s = send_s = proof_s = 0.
    while True:
        tick = perf_counter()
        header = source.read(16)
        header_s += perf_counter()-tick
        require(len(header) == 16, 'Short header')
        magic, size, n, done = HEADER.unpack(header)
        require(magic == MAGIC and done <= len(active) and n == min(384, 432-completed-done)
                and (n or (done and size == 16*done)), 'Invalid dispatch')
        tick = perf_counter()
        terminals = pipe.read(source, size, n, done) if n else source.read(size)
        read_s += perf_counter()-tick
        require(len(terminals) == done*16, 'Incomplete terminals')
        for i, winner, steps, passes in HEADER.iter_unpack(terminals):
            require(i in active and winner < 2 and at[i] == len(choices[i]) == steps-passes,
                    'Invalid terminal, retirement or missing choices')
            active.remove(i)
            completed += 1
            require(dict(deal=i, winner=SEATS[winner], steps=steps, passes=passes,
                         digest=hashes[i].hexdigest()) == checked[i], 'Changed TS verdict')
            for side in range(2):
                streams.pop((i, SEATS[side]), None)
                previous = last.pop((i, side), None)
                if previous is not None:
                    block, offset = previous
                    WORD.pack_into(block, offset+6, 1 if side == winner else -1)
        if not n:
            break
        tick = perf_counter()
        packet, data, rows = pipe.pack()
        pack_s += perf_counter()-tick
        tick = perf_counter()
        deals = [r[0] for r in rows]
        if started < 432:
            for i in deals:
                if i == started:
                    active.add(i)
                    started += 1
                elif i > started:
                    raise ValueError('Out of order refill')
        require(len(active) == n and set(deals) == active, 'Changed dispatch set')
        key = fallback_key(n, max(r[3] for r in rows), max(r[4] for r in rows))
        cold = key is None or key not in buckets
        buckets.add(key)
        legacy = requests(data, rows) if cold or pipe.mode == 'ordinary' else None
        fallback += n if cold else 0
        if pipe.mode == 'ordinary':
            keys = [(r['i'], r['side']) for r in legacy]
            seats(keys, streams, policy, seed)
        ready = perf_counter()
        route_s += ready-tick
        for k, (i, _, p, _, _, length, _, _) in enumerate(rows):
            raw = legacy[k]['row'] if pipe.mode == 'ordinary' else data[2*p:2*(p+length)]
            hashes[i].update(U32.pack(2*length))
            hashes[i].update(raw)
        tick = perf_counter()
        hash_s += tick-ready
        history = pipe.retain()
        retain_s += perf_counter()-tick
        tick = perf_counter()
        if pipe.mode != 'ordinary':
            keys = [(r[0], SEATS[r[1]]) for r in rows]
            seats(keys, streams, policy, seed)
        draws = array('f', (streams[k].getrandbits(24)*2**-24 for k in keys))
        draws_s += perf_counter()-tick
        left = floor-(perf_counter()-ready)
        if left > 0:
            tick = perf_counter()
            sleep(left)
            wait_s += perf_counter()-tick
        tick = perf_counter()
        answers = bytearray()
        for i, side, p, _, menu, _, _, _ in rows:
            choice = choices[i][at[i]]
            require(type(choice) is int and 0 <= choice < menu, 'Invalid move')
            at[i] += 1
            answer = U32.pack(choice)
            answers.extend(answer)
            hashes[i].update(answer)
            WORD.pack_into(history, 2*p+4, choice)
            last[i, side] = history, 2*p
        count += n
        require(sink.write(answers) == len(answers), 'Short response')
        sink.flush()
        send_s += perf_counter()-tick
        # The proof simulates an immutable consumer and overlaps the next
        # Rust transition. A training worker would instead transfer to CUDA.
        tick = perf_counter()
        packet_proof.update(packet)
        draw_proof.update(draws)
        pipe.release()
        proof_s += perf_counter()-tick
    require(not active and not streams and not last and started == completed == 432 and count == info['rows'],
            'Unfinished streams')
    return dict(frames=len(pipe.frames), rows=count, bytes=pipe.offset, fallback=fallback,
                header=header_s, receive=read_s, pack=pack_s, route=route_s, hash=hash_s,
                retain=retain_s, draw=draws_s, wait=wait_s, send=send_s, proof_s=proof_s,
                packet=packet_proof.hexdigest(), draws=draw_proof.hexdigest())


def trial(path, batch, method, delay, pool, decode):
    import fcntl
    import resource

    def actor_time():
        usage = resource.getrusage(resource.RUSAGE_CHILDREN)
        return usage.ru_utime+usage.ru_stime

    require(digest(BINARY.read_bytes()) == ACTOR and path.read_bytes() == batch[1], 'Changed inputs')
    env = {k: v for k, v in os.environ.items() if not k.startswith('TRACE7_')}
    env['TRACE7_POLICY_THREADS'] = '3'
    pipe = Pipe(method, pool, decode)
    cpu, rust, start = thread_time(), actor_time(), perf_counter()
    with subprocess.Popen([BINARY, 'shadow-policy', path], env=env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, pipesize=65536) as child:
        try:
            require(fcntl.fcntl(child.stdout, fcntl.F_GETPIPE_SZ) == 65536, 'Wrong pipe size')
            signal.alarm(120)
            row = run(child.stdout, child.stdin, pipe, batch, delay/1000)
            child.stdin.close()
            require(child.wait(timeout=20) == 0 and not child.stdout.read(1), 'Bad actor exit')
        except BaseException:
            child.kill()
            raise
        finally:
            signal.alarm(0)
    row.update(mode=method, ms=delay, wall=perf_counter()-start, cpu=thread_time()-cpu, rust=actor_time()-rust)
    row['retained'] = pipe.proof()
    return row


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--round', type=int, default=201)
    cli.add_argument('--delay-ms', type=int, nargs='+', default=[0, 5])
    args = cli.parse_args()
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and len(os.sched_getaffinity(0)) <= 4
            and os.getpriority(os.PRIO_PROCESS, 0) >= 15, 'Limit to four background CPUs and hide CUDA')
    require(0 <= args.round < 240 and args.delay_ms in ([0], [5], [0, 5]), 'Bad timing schedule')
    signal.signal(signal.SIGALRM, timeout)
    decode = decoder()
    inputs = batches(args.attempt.absolute(), args.round)
    print(json.dumps(dict(sources=[x[0] for x in inputs], actor=ACTOR, decoder=PIN)), flush=True)
    proofs = {}
    with TemporaryDirectory() as tmp, mmap.mmap(-1, 1536 << 20) as pool:
        tick = perf_counter()
        pool[::4096] = bytes(len(pool)//4096)
        print(json.dumps(dict(prefault=perf_counter()-tick)), flush=True)
        for delay in args.delay_ms:
            for i, batch in enumerate(inputs):
                path = Path(tmp)/'input.json'
                path.write_bytes(batch[1])
                for token in ORDERS[i][::(-1 if delay else 1)]:
                    result = trial(path, batch, METHODS[token], delay, pool, decode)
                    proof = {k: result.pop(k) for k in ('packet', 'draws', 'retained')}
                    proof.update({k: result[k] for k in ('frames', 'rows', 'bytes', 'fallback')})
                    require(proofs.setdefault(i, proof) == proof, 'Changed upload, draw or retained frame')
                    print(json.dumps(dict(tape=i, **result), allow_nan=False), flush=True)
    require(digest(BINARY.read_bytes()) == ACTOR and digest(LIBRARY.read_bytes()) == PIN, 'Changed binaries')
    print(json.dumps(dict(proofs=proofs)), flush=True)


if __name__ == '__main__':
    main()
