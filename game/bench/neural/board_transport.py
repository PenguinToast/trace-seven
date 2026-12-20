"""Replay audited choices over Linux pipes, with and without per-seat board reuse.

Run from game/ with --exe PATH --sha256 HASH --decoder PATH --decoder-sha256 HASH
--arm a --order pddp --delay-ms 5 --threads 4 --pipe-bytes 1048576. Use 65536
for a 64 KiB pipe or 0 for the system default. Each line describes one child.
The delay stands in for inference after decoding. Frame verification counts
towards that delay, as in E853. No GPU, training or live matches.
"""
import argparse
import ctypes as ct
from hashlib import sha256
import json
import os
from pathlib import Path
import signal
from struct import Struct
import subprocess
from time import perf_counter, sleep, thread_time


ROOT = Path('.neural/lookahead-e852')
PINS = {
    'a': 'a664b3c29f37c6a28f9c38074175a6852e10fa6c420f0725a91226885c10a814',
    'b': '8c4cf2e278796850a28e34a598446c1a0b69b85b1a563425b79fb871f3e2d527',
}
MAGIC = 0x37545003 + 31
HEADER, LENGTH = Struct('<4I'), Struct('<I')
LIMIT = 512 << 20


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(data):
    return sha256(data).hexdigest()


def reference(folder, arm, pin=None):
    """Authenticate the workload, frame digests and replies before starting a child."""
    work = folder/(arm+'.json')
    raw = (folder/(arm+'.ref')).read_bytes()
    fingerprint = digest(raw)
    if folder.resolve() == ROOT.resolve():
        require(fingerprint == PINS[arm], 'Changed E852 reference')
    require(pin is None or pin == fingerprint, 'Wrong reference pin')
    source, frames = json.loads(raw)
    workload = work.read_bytes()
    require(digest(workload) == source['workload'] and digest(json.dumps(frames).encode()) == source['canonical'],
            'Changed workload, frames or replies')
    config = json.loads(workload)
    games, parallel = config['games'], config['parallel']
    require(games == source['games'] and games >= parallel > 0 and frames, 'Wrong replay shape')
    finished = rows = 0
    tape = []
    for i, (length, count, done, head, body, answer) in enumerate(frames):
        finished += done
        rows += count
        reply = bytes.fromhex(answer)
        require(0 < length <= LIMIT and 0 <= done <= parallel and finished <= games
                and count == min(parallel, games-finished) and len(reply) == 4*count
                and (count == 0) == (i == len(frames)-1)
                and (count or (done > 0 and length == 16*done))
                and digest(HEADER.pack(MAGIC, length, count, done)) == head,
                f'Invalid archived header or reply at frame {i}')
        tape.append((length, count, done, head, body, reply))
    require(rows == source['rows'] and finished == games, 'Incomplete reference')
    return work, source, tape, fingerprint


def library(path):
    dll = ct.CDLL(str(path))
    dll.board_new.argtypes = []
    dll.board_new.restype = ct.c_void_p
    dll.board_decode.argtypes = [ct.c_void_p, ct.c_char_p, ct.c_size_t, ct.c_uint32, ct.c_uint32,
                                 ct.POINTER(ct.c_uint8), ct.c_size_t]
    dll.board_decode.restype = ct.c_int
    dll.board_drop.argtypes = [ct.c_void_p]
    dll.board_drop.restype = None
    return dll


def decode(dll, state, payload, raw, count, done):
    require(len(payload) >= 4 and LENGTH.unpack_from(payload)[0] == raw, 'Wrong decoded body length')
    data = bytearray(raw)
    dest = (ct.c_uint8 * raw).from_buffer(data)
    status = dll.board_decode(state, payload, len(payload), count, done, dest, raw)
    require(status == 0, f'Board decoder failed with status {status}')
    return memoryview(data).toreadonly()


def transfer(child, dll, state, tape, delay):
    header_s = body_s = decode_s = checked_s = reply_s = 0.
    wire = original = stalls = 0
    for i, (raw, count, done, head_sha, body_sha, reply) in enumerate(tape):
        signal.alarm(30)
        start = perf_counter()
        head = child.stdout.read(HEADER.size)
        split = perf_counter()
        require(len(head) == HEADER.size, f'Short header at frame {i}')
        magic, size, n, ended = HEADER.unpack(head)
        require((n, ended) == (count, done) and magic == MAGIC + (0x20000 if state else 0)
                and (4 <= size <= LIMIT if state else size == raw), f'Unexpected frame {i} header')
        block = child.stdout.read(size)
        end = perf_counter()
        require(len(block) == size, f'Short body at frame {i}')
        if state:
            block = decode(dll, state, block, raw, n, ended)
            head = HEADER.pack(magic-0x20000, raw, n, ended)
            decoded = perf_counter()
            decode_s += decoded-end
        else:
            decoded = end
        # The terminal frame has no reply and is held to the same byte checks.
        require(digest(head) == head_sha and digest(block) == body_sha, f'Changed frame {i}')
        checked_s += perf_counter()-decoded
        if reply:
            left = delay-(perf_counter()-decoded)
            if left > 0:
                sleep(left)
            require(child.stdin.write(reply) == len(reply), f'Short reply at frame {i}')
            child.stdin.flush()
            reply_s += perf_counter()-decoded
        header_s += split-start
        body_s += end-split
        stalls += int(split-start > .005)
        original += raw
        wire += size
    child.stdin.close()
    require(child.wait(timeout=15) == 0 and child.stdout.read(1) == b'', 'Failed child or trailing data')
    headers = HEADER.size*len(tape)
    return dict(frames=len(tape), bytes=original, original_bytes=original+headers, wire_bytes=wire+headers,
                header_s=header_s, body_s=body_s, read_s=header_s+body_s, decode_s=decode_s,
                checked_s=checked_s, reply_s=reply_s, long_headers=stalls)


def timeout(*_):
    raise TimeoutError('Stalled simulator pipe')


def trial(args, dll, mode, reference_data):
    import fcntl
    import resource

    def child_cpu():
        used = resource.getrusage(resource.RUSAGE_CHILDREN)
        return used.ru_utime + used.ru_stime

    work, source, tape, pin = reference_data
    env = dict(os.environ, TRACE7_POLICY_THREADS=str(args.threads))
    for key in ('TRACE7_BOARD_REUSE', 'TRACE7_WIRE_LISTS', 'TRACE7_FRAME_FD', 'TRACE7_REPLAY_REJECTIONS'):
        env.pop(key, None)
    if mode == 'delta':
        env['TRACE7_BOARD_REUSE'] = '1'
    require(digest(args.exe.read_bytes()) == args.sha256 and digest(work.read_bytes()) == source['workload'],
            'Changed simulator or workload')
    cpu, other, start = thread_time(), child_cpu(), perf_counter()
    state = dll.board_new() if mode == 'delta' else None
    require(mode == 'plain' or state, 'Cannot create decoder')
    try:
        with subprocess.Popen([args.exe, 'shadow-policy', work], env=env,
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
            try:
                fd = child.stdout.fileno()
                before = fcntl.fcntl(fd, fcntl.F_GETPIPE_SZ)
                error = 0
                if args.pipe_bytes and before != args.pipe_bytes:
                    try:
                        fcntl.fcntl(fd, fcntl.F_SETPIPE_SZ, args.pipe_bytes)
                    except OSError as exc:
                        error = exc.errno
                pipe = fcntl.fcntl(fd, fcntl.F_GETPIPE_SZ)
                stats = transfer(child, dll, state, tape, args.delay_ms/1000)
            except BaseException:
                child.kill()
                raise
            finally:
                signal.alarm(0)
    finally:
        if state:
            dll.board_drop(state)
    wall = perf_counter()-start
    return dict(arm=args.arm, mode=mode, delay_ms=args.delay_ms, threads=args.threads,
                pipe_requested=args.pipe_bytes, pipe_before=before, pipe=pipe, pipe_errno=error,
                wall_s=wall, cpu_s=thread_time()-cpu, rust_s=child_cpu()-other,
                games=source['games'], rows=source['rows'], exe=args.sha256, decoder=args.decoder_sha256,
                ref_sha256=pin, workload=source['workload'], wire=source['wire'], **stats)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--sha256', required=True)
    cli.add_argument('--decoder', type=Path, required=True)
    cli.add_argument('--decoder-sha256', required=True)
    cli.add_argument('--arm', choices=('a', 'b'), required=True)
    cli.add_argument('--dir', type=Path, default=ROOT)
    cli.add_argument('--ref-sha256', help='Optional independent pin for a newer tape')
    cli.add_argument('--order', default='pddp')
    cli.add_argument('--delay-ms', type=float, default=5.)
    cli.add_argument('--threads', type=int, default=4)
    cli.add_argument('--pipe-bytes', type=int, default=1 << 20)
    args = cli.parse_args()
    require(args.order and set(args.order) <= {'p', 'd'} and 1 <= args.threads <= 64
            and 0 <= args.delay_ms <= 1000 and 0 <= args.pipe_bytes <= 1 << 20, 'Invalid replay settings')
    args.exe = args.exe.resolve(strict=True)
    args.decoder = args.decoder.resolve(strict=True)
    require(digest(args.decoder.read_bytes()) == args.decoder_sha256, 'Changed board decoder')
    data = reference(args.dir, args.arm, args.ref_sha256)
    decoder = library(args.decoder)
    signal.signal(signal.SIGALRM, timeout)
    for token in args.order:
        print(json.dumps(trial(args, decoder, 'delta' if token == 'd' else 'plain', data),
                         allow_nan=False), flush=True)
