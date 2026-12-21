"""E1088. Stateless compact actor routes for the descriptor-based rollout path.

On the CPU operator run python -IB PATH/actor_route.py E1027_ATTEMPT.
This times the original E1082 planner and a synchronous Python FFI on
the same E1083 inputs. Add --tape to measure routing on all wide calls
of that dispatch. No checkpoint loading, CUDA, training or installs.
"""
import argparse
import ctypes as c
import json
import os
from pathlib import Path
from statistics import median
import struct
import subprocess
import sys
import tempfile
from threading import Lock
from time import perf_counter_ns

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from inference import bucket


def build(folder):
    """Build in disposable storage. The library also exports frame_offsets_v1."""
    suffix = '.dll' if os.name == 'nt' else '.dylib' if sys.platform == 'darwin' else '.so'
    lib = Path(folder).resolve()/('actor_route'+suffix)
    subprocess.run(['rustc', '--edition', '2024', '-O', '-C', 'codegen-units=1',
                    '--crate-type', 'cdylib', HERE/'actor_route.rs', '-o', lib],
                   cwd=folder, check=True)
    return lib


class Router:
    """One synchronous planner per pilot. Call after compact_packet.Index.rows,
    before rebasing offsets or mutating inputs. Descriptors must be exclusively
    owned until return. Copy or finish consuming borrowed output before the next
    call, including any nonblocking upload of pinned output.

    The caller keeps its existing dense policy for unsupported shapes, batches
    without a padding slot, or capacity overflows. E1082 also bypassed n <= 32
    in the caller. This lower-level operation supports every compact bucket.
    """
    def __init__(self, library, *, pinned=False):
        lib = c.CDLL(str(Path(library).resolve(strict=True)))
        self._route = lib.actor_route_v1
        self._route.argtypes = [c.c_char_p, c.c_size_t, c.c_void_p, c.c_size_t, c.c_size_t,
                                c.c_void_p, c.c_size_t, c.c_void_p, c.c_size_t, c.c_void_p, c.c_size_t]
        self._route.restype = c.c_int32
        # Bounded scratch for the hash table, compact indices and origins.
        size = lib.actor_route_work_bytes_v1
        size.argtypes = []
        size.restype = c.c_size_t
        self._work = np.zeros((size()+7)//8, dtype=np.uint64)
        self._scratch = self._work.ctypes.data
        self._pinned = pinned
        self._lock = Lock()
        self._buffers = {}

    def route(self, body, rows):
        """Return (graph key, int32 inverse, int32 triples), or None for dense."""
        if (type(body) is not bytes or type(rows) is not np.ndarray or rows.ndim != 2
                or rows.shape[1] != 8 or rows.dtype != np.int32
                or not rows.flags.c_contiguous or not rows.flags.aligned or not len(rows)):
            raise ValueError('Expected frame bytes and contiguous live descriptors')
        with self._lock:
            start = rows.ctypes.data
            end = start + rows.nbytes
            if start < self._scratch+self._work.nbytes and self._scratch < end:
                raise ValueError('Aliased scratch')
            key = bucket(len(rows), int(rows[:, 3].max()), int(rows[:, 4].max()), compact=True)
            if key is None:
                return None
            height, stride, _ = key
            dense = height*stride
            capacity = dense//4
            if key not in self._buffers:
                self._buffers[key] = torch.zeros(dense+3*capacity, dtype=torch.int32,
                                                  device='cpu', pin_memory=self._pinned)
            storage = self._buffers[key]
            if storage.untyped_storage().nbytes() < 4*storage.numel():
                raise ValueError('Truncated route output')
            ptr = storage.data_ptr()
            if start < ptr + 4*storage.numel() and ptr < end:
                raise ValueError('Aliased route output')
            count = self._route(body, len(body), start, len(rows), stride, self._scratch,
                                self._work.nbytes, ptr, dense, ptr+4*dense, capacity)
            if count < 0:
                raise ValueError('Invalid actor routing input')
            if count == 0:
                return None
            return key, storage[:dense], storage[dense:].view(capacity, 3)


def report(attempt, library, repeats):
    import actor_graph as graph
    import actor_projection as probe
    from compact_packet import Index
    from dual_report import require

    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and 1 <= repeats <= 100, 'CPU probe only')
    torch.set_num_threads(1)
    receipt, frames = probe.frames(attempt)
    require(receipt['games'] == 432 and receipt['rows'] == 209471, 'Different dispatch')
    router, index = Router(library), Index(library, 432, 384)
    inputs, results = {}, {}
    with tempfile.TemporaryDirectory() as folder:
        original = probe.inbox.build(folder)
        for k, frame in frames.items():
            header, body = frame[:16], frame[16:]
            rows = index.rows(header, body)
            actual = router.route(body, rows)
            parsed = probe.parse(original, frame)
            if parsed is None:
                require(actual is None and k == 400, 'Unexpected dense fallback')
                continue
            n, (_, board, actions), layout = parsed
            expected = graph.route(board, *layout)
            key = (len(board), board.size(1), actions.size(1))
            require(actual is not None and actual[0] == key and n == len(rows)
                    and all(torch.equal(x, y) and x.dtype == y.dtype and x.is_contiguous()
                            for x, y in zip(actual[1:], expected, strict=True)), 'E1084 mismatch')
            inputs[k] = header, body, expected
            results[k] = dict(n=n, key=key, live=int((board[:, :, 1] != 0).sum()),
                              legal=int((actions[:, :, 1] != 0).sum()))
        require(tuple(inputs) == graph.FRAMES, 'Unexpected sample')
        # Reference times are the native E1082 regions measured by its executable.
        # Python times include the FFI, bucket selection and publishing padded
        # tensors. Neither charges pipe traffic or reference verification.
        samples = {k: [[], [], [], []] for k in inputs}
        with subprocess.Popen([original, '--within'], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE) as process:
            try:
                for j in range(repeats+1):
                    for path in ((0, 1, 1, 0) if j % 2 == 0 else (1, 0, 0, 1)):
                        for k, (header, body, expected) in inputs.items():
                            if path == 0:
                                process.stdin.write(frames[k])
                                process.stdin.flush()
                                n, _, _, _, _, decode, route = map(int, process.stdout.readline().split())
                                require(n == results[k]['n'], 'Reference frame mismatch')
                            else:
                                start = perf_counter_ns()
                                rows = index.rows(header, body)
                                decoded = perf_counter_ns()
                                result = router.route(body, rows)
                                after = perf_counter_ns()
                                decode, route = decoded-start, after-decoded
                                require(result is not None and result[0] == results[k]['key']
                                        and all(torch.equal(x, y) for x, y in
                                                zip(result[1:], expected, strict=True)), 'Reused stale plan')
                            if j:
                                samples[k][2*path].append(decode)
                                samples[k][2*path+1].append(route)
                # The standalone planner's shutdown frame has a single completed
                # game. It is outside the sample and never used as a receipt.
                process.stdin.write(struct.pack('<8I', 0x37545003+31, 16, 0, 1, 0, 0, 1, 0))
                process.stdin.close()
                require(process.wait(timeout=10) == 0 and not process.stdout.read(1), 'Planner exit')
            finally:
                if process.poll() is None:
                    process.kill()
    labels = ('native_decode', 'native_route', 'ffi_decode', 'ffi_route')
    for k, timings in samples.items():
        results[k]['median_us'] = {name: median(seq)/1000 for name, seq in zip(labels, timings, strict=True)}
    return dict(games=receipt['games'], decisions=receipt['rows'], calls_per_frame=2*repeats, frames=results)


def tape(attempt, library):
    """Total cost from a fresh planner. Only report after a complete TS match."""
    import actor_inbox as inbox
    from compact_packet import Index
    import curve_replay
    from dual_report import require
    from hashlib import sha256
    from span_window import _bind

    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and
            sha256(inbox.EXE.read_bytes()).hexdigest() == inbox.PIN, 'Unexpected operator')
    task, arena = next(inbox.tasks(attempt, 120))
    router, index = Router(library), Index(library, 432, 384)
    timings = []

    class Monitor:
        def __init__(self, reader):
            self.reader, self.header = reader, None

        def read(self, size):
            data = self.reader.read(size)
            if self.header is None:
                self.header = data
            else:
                header, self.header = self.header, None
                n = struct.unpack('<4I', header)[2]
                if n > 32:
                    start = perf_counter_ns()
                    rows = index.rows(header, data)
                    decoded = perf_counter_ns()
                    result = router.route(data, rows)
                    after = perf_counter_ns()
                    volume = sum(t.numel()*t.element_size() for t in result[1:]) if result else 0
                    key = result[0] if result else bucket(n, int(rows[:, 3].max()),
                                                          int(rows[:, 4].max()), compact=True)
                    timings.append((key, n, decoded-start, after-decoded, volume))
            return data

    def check(reader, *rest):
        return curve_replay.check_frames(Monitor(reader), *rest)

    proof = _bind(curve_replay.replay, check_frames=check)(task)
    require(proof['games'] == 432 and proof['rows'] == arena['neural_steps'] == 209471,
            'Unexpected tape')
    # Account for rejected plans separately. A dense fallback pays CPU
    # routing cost without ever uploading a map or using the packed graph.
    groups = {}
    for key, n, _, elapsed, size in timings:
        group = groups.setdefault((key, size == 0), dict(key=key, fallback=size == 0,
                                                         calls=0, rows=0, route_ns=0, route_bytes=0))
        group['calls'] += 1
        group['rows'] += n
        group['route_ns'] += elapsed
        group['route_bytes'] += size
    _, lanes, decode, route, volume = zip(*timings)
    return dict(wide_calls=len(lanes), wide_rows=sum(lanes), fallback=volume.count(0),
                route_bytes=sum(volume), decode_ms=sum(decode)/1e6, route_ms=sum(route)/1e6,
                groups=list(groups.values()))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--repeats', type=int, default=10)
    parser.add_argument('--library', type=Path)
    parser.add_argument('--tape', action='store_true')
    args = parser.parse_args()
    if args.library:
        result = report(args.attempt, args.library, args.repeats)
        if args.tape:
            result['tape'] = [tape(args.attempt, args.library) for _ in range(3)]
        print(json.dumps(result, allow_nan=False))
    else:
        # Windows holds a loaded DLL open for the process lifetime.
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run([sys.executable, '-IB', __file__, *sys.argv[1:],
                            '--library', build(tmp)], check=True)
