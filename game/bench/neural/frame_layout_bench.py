"""Compare CPU frame handling on archived net/net games. No CUDA or weights.

From game/ use python -B bench/neural/frame_layout_bench.py --exe SIM ROUND.json ...
Provide the original .ready.json, .choices.json and .audit.json for each round.
Both orders run on each frame. Times exclude the simulator, copies from the pipe,
GPU operations, score processing, sending moves and evidence comparisons.
"""
import argparse
from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import random
import subprocess
import sys
from time import perf_counter_ns
from types import SimpleNamespace

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _draws
from dual_report import require
from frame_layout import LayoutDriver, Stager
from native import Driver, HEADER, manual_features, read
from native_audit import _verify
from native_forward import Forward, _SEAT
from wire import words


class Reference(Forward):
    def _upload(self, host, n, b, a):
        return host, n, b, a

    def stage(self, batch):
        # arena._decide's ordinary packed path up to Forward._upload.
        if any(x['pilot'] != 'net' or 'search' in x or 'row' not in x for x in batch):
            raise ValueError('Expected a complete manual training batch')
        if any('search' in x for x in batch):
            raise ValueError('Unexpected search')
        indices = [i for i, x in enumerate(batch) if x['pilot'] == 'net' and 'row' in x]
        seats = [(batch[i]['i'], batch[i]['side']) for i in indices]
        rows = [words(batch[i]['row']) for i in indices]
        slots = [2*x['i'] + _SEAT[x['side']] for x in batch]
        if min(slots) < 0 or max(slots) >= 2*self.games or len(set(slots)) != len(slots):
            raise ValueError('Invalid or duplicate game seat')
        return seats, rows, self._pack(batch, slots)


class Arm:
    def __init__(self, spec, *, reference):
        self.reference = reference
        self.generators = {}
        self.seed = spec['seed']
        self.pipe = SimpleNamespace(stdin=BytesIO())
        jobs = [dict(index=i, corp='net', runner='net') for i in range(spec['games'])]
        args = (self.pipe, jobs, spec['parallel'])
        flags = manual_features(spec)
        if reference:
            self.driver = Driver(*args, forced_passes=True, shadow=True, defer_hashes=True, **flags)
            model = SimpleNamespace(width=192, device=torch.device('cpu'),
                                    spec={'dimensions': {'board': 32, 'actions': 36}})
            self.stager = Reference(model, None, len(jobs), optimized=True)
        else:
            self.driver = LayoutDriver(*args, **flags)
            self.stager = Stager()
        self.times = Counter()

    def prepare(self, header, body, first):
        parts = iter((header, body))
        self.pipe.stdout = SimpleNamespace(read=lambda size: next(parts))
        begin = perf_counter_ns()
        frame = self.driver.receive(0)
        batch = frame['batch']
        if not batch:
            return frame['results'], None
        if self.reference:
            for x in batch:
                seat = x['i'], x['side']
                if seat not in self.generators:
                    self.generators[seat] = random.Random(json.dumps([0, self.seed, *seat]))
            seats, rows, staged = self.stager.stage(batch)
        else:
            seats = batch.seats
            for seat in seats:
                if seat not in self.generators:
                    self.generators[seat] = random.Random(json.dumps([0, self.seed, *seat]))
            staged = self.stager.stage(batch)
        boundary = perf_counter_ns()
        self.driver.drain_hashes()
        retained = [row.copy() for row in rows] if self.reference else batch.retained()
        end = perf_counter_ns()
        self.times['pre_ns'] += boundary-begin
        self.times['post_ns'] += end-boundary
        self.times['first_ns' if first else 'second_ns'] += end-begin
        # Synthetic seat streams check ordering only. Rust sees the audited tape.
        draws = _draws(seats, self.generators)
        return frame['results'], (seats, staged, retained, draws)


def compare(a, b):
    seats, (host, n, board, menu), rows, draws = a
    other, staged, copies, randoms = b
    require(seats == other and (n, board, menu) == staged[1:] and torch.equal(host, staged[0])
            and draws.tobytes() == randoms.tobytes()
            and all(x.tobytes() == y.tobytes() for x, y in zip(rows, copies, strict=True)),
            'Changed policy input, history addresses, retained rows or random streams')
    return n, board, menu, host.numel()*2


def measure(path, exe, pairs):
    marker = path.with_suffix('.ready.json').read_bytes()
    hashes = json.loads(marker)['files']
    inputs = []
    for suffix in ('.json', '.choices.json', '.audit.json'):
        raw = path.with_suffix(suffix).read_bytes()
        require(sha256(raw).hexdigest() == hashes[suffix], 'Changed '+suffix)
        inputs.append(json.loads(raw))
    spec, choices, audit = inputs
    n = spec['games']
    recovered = set(audit['replayed'])
    require(spec['forced_passes'] is True and spec.get('current_links') and len(spec['pairs']) == n
            and len(choices) == len(audit['checked']) == n and len(recovered) == len(audit['replayed'])
            and set(audit['disputed']) <= recovered <= set(range(n)), 'Expected a verified compact rotation')
    # A separate pair of drivers per repetition keeps all history, hashing and
    # sampling continuous. Alternate which implementation touches the bytes first.
    arms = [(Arm(spec, reference=True), Arm(spec, reference=False)) for _ in range(2*pairs)]
    ref = arms[0][0].driver
    ends, frames, rows, total = {}, 0, 0, 0
    boards, menus = set(), set()
    with subprocess.Popen([exe, 'shadow-policy', path], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        try:
            while ref.remaining[0]:
                header = read(proc.stdout, HEADER.size)
                size = HEADER.unpack(header)[1]
                require(size <= 2**29, 'Invalid frame size')
                body = read(proc.stdout, size)
                for j, pair in enumerate(arms):
                    first, second = pair if (j+frames) % 2 == 0 else pair[::-1]
                    results, a = first.prepare(header, body, True)
                    other, b = second.prepare(header, body, False)
                    require(results == other and (a is None) == (b is None)
                            and first.driver.pending == second.driver.pending == ref.pending, 'Changed frame')
                    if j == 0:
                        for r in results:
                            ends[r['i']] = r
                    if a is not None:
                        count, board, menu, size = compare(a, b)
                        if j == 0:
                            rows += count
                            total += size
                            boards.add(board)
                            menus.add(menu)
                if ref.pending:
                    moves = [choices[i][len(ref.trace[i])] for i, _ in ref.pending]
                    for pair in arms:
                        for arm in pair:
                            arm.driver.send(0, moves)
                    proc.stdin.write(ref.process.stdin.getvalue())
                    proc.stdin.flush()
                    for pair in arms:
                        for arm in pair:
                            arm.pipe.stdin.seek(0)
                            arm.pipe.stdin.truncate()
                    frames += 1
            proc.stdin.close()
            require(not proc.stdout.read(1) and proc.wait() == 0, 'Incomplete simulator exit')
        finally:
            if proc.poll() is None:
                proc.kill()
    require(len(ends) == n and rows == sum(map(len, choices)), 'Missing completed games')
    for pair in arms:
        for arm in pair:
            require(arm.driver.trace == choices and not arm.driver.remaining[0], 'Changed move tape')
            for i, entry in enumerate(audit['checked']):
                require(ends[i]['winner'] is not None, 'Unsupported game')
                _verify(i, entry, ends[i], arm.driver.hashes[i].hexdigest())

    def mean(index):
        counts = sum((pair[index].times for pair in arms), Counter())
        return {k: v/len(arms) for k, v in counts.items()}

    return dict(workload=str(path), marker=sha256(marker).hexdigest(), games=n, frames=frames,
                originally_recovered=len(recovered), steps=sum(x['steps'] for x in ends.values()),
                rows=rows, bytes=total, distinct_board_maxima=len(boards), distinct_menu_maxima=len(menus),
                repetitions=len(arms), reference=mean(0), layout=mean(1))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--pairs', type=int, default=1)
    parser.add_argument('rounds', type=Path, nargs='+')
    args = parser.parse_args()
    if args.pairs < 1 or len(set(p.resolve() for p in args.rounds)) != len(args.rounds):
        parser.error('Expected positive pairs and distinct workloads')
    torch.set_num_threads(1)
    for path in args.rounds:
        print(json.dumps(measure(path, args.exe, args.pairs), allow_nan=False), flush=True)
