"""E497. Replay accepted compact 9 games and time just the two CPU actor guards.

Run with the training Python from game/:
    python -B bench/neural/guard_replay.py --library DLL --exe SIM PATH/0008.json
Supply trusted local binaries and extracted workloads with their ready markers,
choice tapes and TypeScript audits. Each frame runs in both orders. Divide each
guard's total nanoseconds by repeats_per_guard for one pass over the stream.
No model, GPU transfers, inference, optimizer or new policy draws are involved.
"""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path
import sys
from time import perf_counter_ns
from types import SimpleNamespace

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_guard import Guard
from actor_speed import inspect
from inference import bucket
from link_reduce import WIDE
from native import manual_features, manual_profile
from native_forward import Forward
from native_replay import replay


class Bench(Forward):
    def __init__(self, guard, pairs):
        # Forward._pack needs only these fields. Use its actual host allocation,
        # slot prefix, padding and copy order right up to the upload boundary.
        model = SimpleNamespace(width=192, device=torch.device('cpu'),
                                spec={'dimensions': {'board': 32, 'actions': 36}})
        super().__init__(model, None, 432, optimized=True)
        self.guard, self.pairs = guard, pairs
        self.frames = Counter()
        self.routes = Counter()
        self.groups = defaultdict(Counter)

    def observe(self, batch):
        self._pack(batch, [2*x['i'] + int(x['side'] == 'runner') for x in batch])

    def _upload(self, host, n, b, a):
        key = bucket(n, b, a, compact=True)
        group = self.groups['dynamic' if key is None else 'x'.join(map(str, key))]
        data = host.numpy()
        before = data.tobytes()
        peak, sends = expected = inspect(host, n, b, a)
        route = 'dynamic' if key is None else 'ordered' if peak < WIDE else 'wide'
        if self.guard(host, n, b, a) != expected or before != data.tobytes():
            raise ValueError(f'Changed guard result or staging buffer at frame {self.frames["frames"]}')

        # One untimed comparison above. Balance the measured first/second
        # position within each frame, alternating the starting order per bucket.
        for i in range(2*self.pairs):
            flip = (group['frames'] + i) % 2
            first, second = (self.guard, inspect) if flip else (inspect, self.guard)
            start = perf_counter_ns()
            x = first(host, n, b, a)
            mid = perf_counter_ns()
            y = second(host, n, b, a)
            end = perf_counter_ns()
            if x != expected or y != expected:
                raise ValueError(f'Unstable {route} guard result at frame {self.frames["frames"]}')
            if flip:
                group['rust_first_ns'] += mid-start
                group['numpy_second_ns'] += end-mid
            else:
                group['numpy_first_ns'] += mid-start
                group['rust_second_ns'] += end-mid
        if before != data.tobytes():
            raise ValueError('Guard modified the host buffer')
        group.update(frames=1, rows=n, sends=sends)
        self.routes[route] += n
        self.frames['frames'] += 1
        self.frames['peak'] = max(self.frames['peak'], peak)


def measure(path, exe, guard, pairs):
    marker = path.with_suffix('.ready.json').read_bytes()
    hashes = json.loads(marker)['files']
    for suffix in ('.json', '.choices.json', '.audit.json'):
        if sha256(path.with_suffix(suffix).read_bytes()).hexdigest() != hashes[suffix]:
            raise ValueError(f'Changed input {path.with_suffix(suffix)}')
    spec = json.loads(path.read_bytes())
    if (spec['games'] != 432 or spec['parallel'] != 384 or len(spec['pairs']) != 432 or
            manual_profile(spec['forced_passes'], **manual_features(spec)) != 'manual-compact-9-pass'):
        raise ValueError('Expected a complete compact 9 update')
    bench = Bench(guard, pairs)
    result = replay(path, exe, observe=bench.observe)
    total = sum(bench.groups.values(), Counter())
    if (result['complete'] != 432 or result['unsupported'] or result['mismatched']
            or result['rows'] != total['rows'] or result['rows'] != sum(bench.routes.values())
            or bench.frames['frames'] != total['frames']):
        raise ValueError('Incomplete or mismatched guard replay')
    return dict(audit=result, marker=sha256(marker).hexdigest(), repeats_per_guard=2*pairs,
                peak=bench.frames['peak'], route_rows=bench.routes, total=total, buckets=bench.groups)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--library', type=Path, required=True)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--pairs', type=int, default=1, help='Pairs of opposite execution orders per frame')
    parser.add_argument('workloads', type=Path, nargs='+')
    args = parser.parse_args()
    if args.pairs < 1 or len({p.resolve() for p in args.workloads}) != len(args.workloads):
        parser.error('Expected positive pairs and distinct workload files')
    torch.set_num_threads(1)
    guard = Guard(args.library.resolve(strict=True))
    for workload in args.workloads:
        print(json.dumps(measure(workload, args.exe, guard, args.pairs), allow_nan=False), flush=True)
