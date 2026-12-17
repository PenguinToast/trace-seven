"""Offline CPU test of packing one immutable native driver body in Rust.

From game/ (use the resulting platform library name):
    rustc --edition 2024 --crate-type cdylib -O -C codegen-units=1 --out-dir .neural bench/rust/frame_pack.rs
    python -B bench/neural/frame_pack.py .neural/native-c2/scratch/0000.json --exe .neural/progress-e66.exe --library .neural/frame_pack.dll

The driver is still responsible for validating episode lifetimes, matching
terminals and submitting audit hashes. This experiment measures CPU assembly
only. It never replaces the simulation, recording, or policy path.
"""
import argparse
from collections import Counter, defaultdict, deque
import ctypes as ct
import json
import os
from pathlib import Path
from random import Random
from statistics import median
import sys
from time import perf_counter
from types import SimpleNamespace
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import native_replay
from model import CATALOG, COMPACT_PROFILES, STATE
from native_forward import Forward


_LIMIT = 1 << 29
_DIMS = dict(state=48, board=32, actions=36)


class FramePacker:
    """One reusable staging allocation. Views expire on the next pack.

    `games` counts original histories, `ordinals` maps local retry IDs back
    to those originals. Pass a trusted, locally compiled library only.
    """

    def __init__(self, library, games, cards, *, profile, shadow, ordinals=None, max_bytes=_LIMIT, pin_memory=False):
        if (sys.byteorder != 'little' or STATE != 48 or profile not in COMPACT_PROFILES
                or type(shadow) is not bool or type(games) is not int or not 0 < games <= 1 << 24
                or type(cards) is not int or not 0 < cards <= 32767
                or type(max_bytes) is not int or not 0 < max_bytes <= _LIMIT or max_bytes % 2):
            raise ValueError('Invalid compact pack configuration')
        ids = range(games) if ordinals is None else tuple(ordinals)
        if (not 0 < len(ids) <= games or any(type(i) is not int or not 0 <= i < games for i in ids)
                or len(set(ids)) != len(ids)):
            raise ValueError('Invalid local-to-original game mapping')
        self._ids = (ct.c_uint32 * len(ids))(*ids)
        self._flags = 2 * shadow + profile.endswith('-pass')
        self._magic = native.POLICY_MAGIC + 4 * (int(profile.split('-')[2]) - 2) + self._flags
        self._games, self._cards, self._limit = games, cards, max_bytes
        self._dims = (ct.c_uint32 * 2)()
        self._fn = ct.CDLL(str(Path(library).resolve())).compact_pack
        word = ct.c_uint32
        self._fn.argtypes = (ct.c_char_p, ct.c_size_t, word, word, word, ct.POINTER(word),
                             word, word, word, ct.c_void_p, ct.c_size_t, ct.POINTER(word))
        self._fn.restype = ct.c_int64
        self._pin_memory = pin_memory
        self._host = torch.zeros(0, dtype=torch.int16)
        self.shape = (0, 0, 0)

    def stage(self, header, body):
        """Validate and stage a nonempty frame, excluding all labels and metadata."""
        if type(header) is not bytes or len(header) != native.HEADER.size or type(body) is not bytes:
            raise ValueError('Expected immutable wire header and body')
        magic, size, n, done = native.HEADER.unpack(header)
        if magic != self._magic or size != len(body) or size > _LIMIT or not n:
            raise ValueError('Invalid compact driver header')
        while True:
            host = self._host
            capacity = 2 * host.numel()
            required = self._fn(body, size, n, done, self._flags, self._ids, len(self._ids),
                                self._games, self._cards, host.data_ptr(), capacity, self._dims)
            if required == -2 or required > self._limit:
                raise ValueError('Padded frame exceeds byte limit')
            if required <= 0:
                raise ValueError('Invalid compact driver body')
            if required <= capacity:
                break
            allocation = min(self._limit, 1 << (required - 1).bit_length())
            self._host = torch.zeros(allocation // 2, dtype=torch.int16, pin_memory=self._pin_memory)
        self.shape = n, *self._dims
        return host[:required // 2]

    def pack(self, header, body):
        """Include the same CPU tensor views and widening as Forward._pack."""
        raw = self.stage(header, body)
        n, b, a = self.shape
        split = STATE + b * 32
        slots = raw[:4*n].view(torch.int64)
        x = raw[4*n:].view(n, split + a * 36).int()
        return (x[:, :STATE], x[:, STATE:split].view(n, b, 32), x[:, split:].view(n, a, 36)), slots


class FrameForward(Forward):
    """One integrated fixed-action replay. Blocking readback retires each upload."""

    def __init__(self, model, graphs, games, library):
        super().__init__(model, graphs, games, optimized=True)
        self.library = library
        self._current = None

    def stager(self, begin, count):
        return FramePacker(self.library, self.games, len(self.model.spec['cardIds']),
                           profile=self.model.spec['profile'], shadow=True,
                           ordinals=range(begin, begin + count), pin_memory=self.model.device.type == 'cuda')

    def run_frame(self, batch, stager, frame):
        if not frame or self._current is not None:
            raise ValueError('Expected one synchronous driver frame')
        self._current = stager, frame
        try:
            return self.run(batch)
        finally:
            self._current = None

    def _pack(self, batch, slots):
        if self._current is None:
            raise ValueError('Missing binary policy frame')
        stager, frame = self._current
        raw = stager.stage(*frame)
        n, b, a = stager.shape
        # Cross-check the local-to-global mapping against the independently
        # decoded driver batch before indexing any recurrent memory.
        if n != len(batch) or raw[:4*n].view(torch.int64).tolist() != slots:
            raise ValueError('Inconsistent frame history mapping')
        return self._upload(raw, n, b, a)


class _StageClock:
    """Time the first slice of an already-filled buffer before to() / int().

    Both packers still run their real CPU widening and return the real views.
    This measures the same boundary without copying the Python packing loop.
    """

    def __init__(self, host):
        self.tensor = host
        self.numel = host.numel
        self.data_ptr = host.data_ptr

    def __getitem__(self, key):
        result = self.tensor[key]
        self.ready = perf_counter()
        return result


def capture(path, exe, per_size):
    """Reservoir sample exact header/body pairs and decoded rows in one audited replay."""
    # The production driver reads header then body. Keep only those two
    # references until observe(), without concatenating or serializing rows.
    wire = deque(maxlen=2)
    read = native.read
    counts, samples = Counter(), defaultdict(list)
    rng = Random(42)

    def tap(pipe, size):
        data = read(pipe, size)
        wire.append(data)
        return data

    def observe(batch):
        n = len(batch)
        group = next(k for k in (1, 8, 32, 128, 256, 384, 1 << 24) if n <= k)
        counts[group] += 1
        slot = rng.randrange(counts[group])
        if slot < per_size:
            header, body = wire
            if native.HEADER.unpack(header)[2] != n:
                raise ValueError('Unexpected driver read layout')
            item = (header, body, batch, [2*x['i'] + int(x['side'] == 'runner') for x in batch])
            if len(samples[group]) < per_size:
                samples[group].append(item)
            else:
                samples[group][slot] = item

    with patch.object(native, 'read', tap):
        report = native_replay.replay(path, exe, observe=observe)
    if report['complete'] != report['games']:
        raise ValueError(f'Incomplete replay: {report}')
    return report, counts, samples


@torch.inference_mode()
def benchmark(args):
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    spec = json.loads(args.workload.read_bytes())
    features = ('live_ice', 'subroutines', 'captions', 'run_history', 'corp_text')
    profile = 'manual-compact-' + str(2 + sum(spec.get(f, False) for f in features))
    if spec['forced_passes']:
        profile += '-pass'
    rust = FramePacker(args.library, spec['games'], len(json.loads(CATALOG.read_bytes())),
                       profile=profile, shadow=True)
    model = SimpleNamespace(width=1, device=torch.device('cpu'), spec={'dimensions': _DIMS})
    baseline = Forward(model, None, spec['games'], optimized=True)
    report, counts, samples = capture(args.workload, args.exe, args.per_size)
    print(json.dumps(dict(profile=profile, replay=report, population_frames=counts)), flush=True)

    methods = {
        'forward': lambda h, d, batch, slots: baseline._pack(batch, slots),
        'rust': lambda h, d, batch, slots: rust.pack(h, d),
    }
    # Warm both allocations to peak size. Verify every staging byte, seat,
    # widened tensor and padding position before starting any clocks.
    stats = {}
    for group, frames in sorted(samples.items()):
        shapes, wire, packed, visible = [], 0, 0, 0
        for item in frames:
            original, expected = methods['forward'](*item)
            current, index = methods['rust'](*item)
            n, b, a = rust.shape
            total = n * (4 + STATE + b * 32 + a * 36)
            if (not torch.equal(index, expected)
                    or not torch.equal(rust._host[:total], baseline._host[:total])
                    or not all(torch.equal(x, y) for x, y in zip(original, current, strict=True))):
                raise AssertionError('Staging differs from Forward._pack')
            shapes.append((n, b, a))
            wire += len(item[0]) + len(item[1])
            packed += 2 * total
            visible += sum(len(x['row']) - 8 - 2 * int.from_bytes(x['row'][:2], 'little')
                           for x in item[2])
        rows = sum(n for n, _, _ in shapes)
        stats[group] = dict(frames=len(frames), rows=rows, wire_bytes=wire, assembled_bytes=packed,
                            padding_bytes=packed-visible-8*rows,
                            ranges=[[min(s), max(s)] for s in zip(*shapes)])

    baseline._host = _StageClock(baseline._host)
    rust._host = _StageClock(rust._host)

    def timed(key, frames, loops):
        fn = methods[key]
        clock = (baseline if key == 'forward' else rust)._host
        total = assembly = 0.
        for _ in range(loops):
            for item in frames:
                start = perf_counter()
                fn(*item)
                stop = perf_counter()
                if not start <= clock.ready <= stop:
                    raise RuntimeError('Host allocation or upload boundary changed')
                assembly += clock.ready - start
                total += stop - start
        return assembly / loops, total / loops

    for group in sorted(samples) + ['all']:
        frames = samples[group] if group != 'all' else [f for v in samples.values() for f in v]
        if group == 'all':
            fields = ('frames', 'rows', 'wire_bytes', 'assembled_bytes', 'padding_bytes')
            stats[group] = {field: sum(v[field] for v in stats.values()) for field in fields}
        summary = stats[group]
        times = defaultdict(list)
        loops = max(1, min(32, 4096 // summary['rows']))
        for repeat in range(args.repeats):
            for key in reversed(methods) if repeat % 2 else methods:
                assembly, total = timed(key, frames, loops)
                times[key + '_stage'].append(assembly)
                times[key].append(total)
        print(json.dumps(dict(group=group, **summary,
                              median_ms={k: round(median(v)*1000, 4) for k, v in times.items()},
                              rows_per_s={k: round(summary['rows']/median(v)) for k, v in times.items()},
                              stage_speedup=round(median(times['forward_stage']) / median(times['rust_stage']), 3),
                              speedup=round(median(times['forward']) / median(times['rust']), 3))))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('workload', type=Path)
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--library', required=True, type=Path)
    parser.add_argument('--per-size', type=int, default=8)
    parser.add_argument('--repeats', type=int, default=9)
    args = parser.parse_args()
    if not 1 <= args.per_size <= 32 or not 1 <= args.repeats <= 100:
        parser.error('Expected --per-size 1..32 and --repeats 1..100')
    benchmark(args)
