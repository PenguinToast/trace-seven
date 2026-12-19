"""Compare the exact shadow simulator over a pipe and the in-process callback.

Use two locally compiled binaries from the same source and thread setting.
Only for fixed-action measurement against verified training tapes. The Python
driver still checks every row and digest. No GPU, PPO, or live policy calls.
"""
import argparse
from contextlib import contextmanager
import ctypes as ct
import hashlib
import json
import os
import socket
from pathlib import Path
from queue import SimpleQueue
from statistics import median
from struct import Struct
import subprocess
import sys
from threading import Thread
from time import perf_counter
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
HEADER = Struct("<4I")


_EXCHANGE = ct.CFUNCTYPE(ct.c_int, ct.c_void_p, ct.c_size_t, ct.c_void_p, ct.c_size_t)


def load(path):
    run = ct.CDLL(str(path.resolve(strict=True))).trace7_shadow_v1
    run.argtypes = (ct.c_char_p, ct.c_size_t, _EXCHANGE)
    run.restype = ct.c_int
    return run


class Channel:
    """One synchronous batch outstanding. Neither borrowed pointer leaves _exchange."""
    def __init__(self, run, workload):
        self._run, self._workload = run, workload
        self._frames, self._answers = SimpleQueue(), SimpleQueue()
        self._size = self._body = self._code = self._failure = None
        self._eof = self._cancelled = False
        self._thread = Thread(target=self._serve, name='shadow-bridge')
        self.stdin = self.stdout = self

    def _exchange(self, frame, size, reply, count):
        # Never unwind into the foreign caller. Copy the wire bytes before
        # publication. Rust can recycle them immediately after receiving moves.
        try:
            if self._cancelled:
                return 1
            width = HEADER.size
            if not width <= size <= width + (1 << 29):
                raise ValueError('Invalid frame size')
            header = ct.string_at(frame, width)
            _, payload, rows, _ = HEADER.unpack(header)
            if size != width + payload or count != 4 * rows:
                raise ValueError('Mismatched reply or frame size')
            self._frames.put((header, ct.string_at(frame + width, payload), count))
            if count:
                data = self._answers.get()
                if data is None:
                    return 1
                if type(data) is not bytes or len(data) != count:
                    raise ValueError('Unexpected response extent')
                ct.memmove(reply, data, count)
            return 0
        except BaseException as error:
            self._failure = error
            return 1

    def _serve(self):
        try:
            self._code = self._run(self._workload, len(self._workload), _EXCHANGE(self._exchange))
        except BaseException as error:
            self._failure = error
            self._code = 1
        finally:
            self._frames.put(None)

    def __enter__(self):
        self._thread.start()
        return self

    def read(self, size):
        if self._body is not None:
            if size != len(self._body):
                raise ValueError('Expected a complete frame body')
            data, self._body = self._body, None
            return data
        if self._size:
            raise RuntimeError('Missing response to current frame')
        if self._eof:
            return b''
        item = self._frames.get()
        if item is None:
            self._eof = True
            if self._failure is not None:
                raise RuntimeError('In-process exchange failed') from self._failure
            if self._code:
                raise RuntimeError(f'In-process simulator failed ({self._code})')
            return b''
        header, self._body, self._size = item
        if size != len(header):
            raise ValueError('Expected a complete frame header')
        return header

    def write(self, data):
        if self._body is not None or not self._size or type(data) is not bytes or len(data) != self._size:
            raise ValueError('Missing frame or invalid policy answer')
        self._size = None
        self._answers.put(data)
        return len(data)

    def flush(self):
        pass

    def close(self):
        if self._body is not None or self._size:
            raise RuntimeError('Unconsumed frame')

    def kill(self):
        self._cancelled = True
        self._answers.put(None)

    def poll(self):
        return self._code

    def wait(self):
        self._thread.join()
        return self._code

    def __exit__(self, *_):
        self.kill()
        self.wait()


def launch_shadow(run, path, exe):
    """An anonymous socket, larger pipe or callback with identical reply framing."""
    command = [exe, 'shadow-policy', path]
    if run is None:
        return subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    if run == 'large-pipe':
        if sys.platform != 'linux':
            raise ValueError('Pipe size experiment requires Linux')
        import fcntl
        worker = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, pipesize=1 << 20)
        try:
            if any(fcntl.fcntl(stream, fcntl.F_GETPIPE_SZ) != 1 << 20 for stream in (worker.stdin, worker.stdout)):
                raise ValueError('Unexpected effective pipe capacity')
        except BaseException:
            with worker:
                worker.kill()
            raise
        return worker
    if run == 'socket':
        if sys.platform != 'linux':
            raise ValueError('Socket experiment requires Linux')
        receiver, sender = socket.socketpair()
        with receiver, sender:
            sender.setsockopt(socket.SOL_SOCKET, socket.SO_SNDBUF, 1 << 20)
            reader = receiver.makefile('rb')
            try:
                worker = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=sender)
            except BaseException:
                reader.close()
                raise
            worker.stdout = reader
            return worker
    return Channel(run, path.read_bytes())


@contextmanager
def transport(run, path, exe):
    """Limit replacement to the shadow process in this isolated benchmark."""
    if run is None:
        yield
        return
    import native
    pipe = native.subprocess.PIPE

    def launch(cmd, *, stdin, stdout):
        if cmd != [exe, 'shadow-policy', path] or stdin != pipe or stdout != pipe:
            raise ValueError('Expected the selected shadow simulator only')
        return launch_shadow(run, path, exe)

    with patch.object(native, 'subprocess', SimpleNamespace(PIPE=pipe, Popen=launch)):
        yield


def trial(path, exe, run):
    # Require identical grouping and row order too. Per-game hashes alone
    # cannot expose a changed interleaving, which would alter CUDA inputs.
    import native_replay
    order = hashlib.sha256()
    batches = volume = 0

    def observe(batch):
        nonlocal batches, volume
        batches += 1
        order.update(len(batch).to_bytes(4, 'little'))
        for item in batch:
            order.update(item['i'].to_bytes(4, 'little'))
            volume += len(item['row'])

    with transport(run, path, exe):
        row = native_replay.replay(path, exe, observe=observe)
    if row['complete'] != row['games'] or row['regressions'] or row['unsupported'] or row['mismatched']:
        raise ValueError('Incomplete or changed shadow replay')
    seconds = row.pop('seconds')
    return dict(row, batches=batches, bytes=volume, dispatch=order.hexdigest()), seconds


def wire_trial(path, exe, run, expected):
    """Standard-library-only transport check on a prevalidated whole-stream hash.

    The companion .inputs contains little-endian u32 replies in dispatch
    order. Wait for each whole frame before answering, as a policy would.
    """
    replies = path.with_suffix('.inputs').read_bytes()
    if not replies or len(replies) % 4:
        raise ValueError('Invalid answer tape')
    digest = hashlib.sha256()
    used = batches = size = 0
    start = perf_counter()
    with launch_shadow(run, path, exe) as proc:
        try:
            while True:
                header = proc.stdout.read(HEADER.size)
                if len(header) != HEADER.size:
                    raise ValueError('Truncated policy header')
                _, nbytes, count, _ = HEADER.unpack(header)
                if nbytes > 1 << 29 or used + count*4 > len(replies):
                    raise ValueError('Excess frame or missing answers')
                body = proc.stdout.read(nbytes)
                if len(body) != nbytes:
                    raise ValueError('Truncated policy body')
                digest.update(header)
                digest.update(body)
                size += len(header) + nbytes
                if not count:
                    break
                stop = used + count*4
                proc.stdin.write(replies[used:stop])
                proc.stdin.flush()
                batches += 1
                used = stop
            proc.stdin.close()
            if proc.stdout.read(1) or proc.wait() or used != len(replies):
                raise ValueError('Incomplete stream or extra replies')
        finally:
            if proc.poll() is None:
                proc.kill()
    elapsed = perf_counter() - start
    if digest.hexdigest() != expected:
        raise ValueError('Unrecognized full stream')
    return dict(workload=str(path), batches=batches, bytes=size, rows=used//4, wire=expected), elapsed


def compare(path, exe, run, repeat, *, wire=None):
    if repeat < 1 or run is None:
        raise ValueError('Expected paired runs')
    mode_name = run if isinstance(run, str) else 'bridge'
    times = {'pipe': [], mode_name: []}
    reference = None
    for i in range(repeat):
        for mode in (('pipe', mode_name) if i % 2 == 0 else (mode_name, 'pipe')):
            interface = run if mode == mode_name else None
            proof, elapsed = (wire_trial(path, exe, interface, wire) if wire is not None else
                              trial(path, exe, interface))
            if reference is None:
                reference = proof
            if proof != reference:
                raise ValueError('Driver evidence diverged')
            times[mode].append(elapsed)
    return dict(**reference, seconds=times, speedup=median(times['pipe']) / median(times[mode_name]))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('rounds', nargs='+', type=Path)
    p.add_argument('--exe', type=Path, required=True)
    option = p.add_mutually_exclusive_group(required=True)
    option.add_argument('--library', type=Path)
    option.add_argument('--alternative', choices=('large-pipe', 'socket'))
    p.add_argument('--repeat', type=int, default=2)
    p.add_argument('--wire-sha256', help='Time just transport and full wire hashing with a .inputs tape')
    args = p.parse_args()
    if args.wire_sha256 is not None and len(args.rounds) != 1:
        p.error('Expected one tape and one full wire digest')
    def pins(path):
        tapes = ('.inputs',) if args.wire_sha256 else ('.choices.json', '.audit.json')
        files = [args.exe, path, *(path.with_suffix(tape) for tape in tapes)]
        if args.library:
            files.append(args.library)
        return {str(f): hashlib.sha256(f.read_bytes()).hexdigest() for f in files}

    for path in args.rounds:
        expected = pins(path)
        run = load(args.library) if args.library else args.alternative
        result = compare(path, args.exe, run, args.repeat, wire=args.wire_sha256)
        if pins(path) != expected:
            raise ValueError('Input changed during measurement')
        result.update(sha256=expected, threads=os.environ.get('TRACE7_POLICY_THREADS', '1'))
        print(json.dumps(result, allow_nan=False), flush=True)


if __name__ == '__main__':
    main()
