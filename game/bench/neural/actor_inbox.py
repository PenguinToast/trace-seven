"""E1078. Measure a seat-local board projection plan on E1027 actor frames.

From the operator game/ on Windows run python -IB PATH/actor_inbox.py ATTEMPT.
Requires rustc and .neural/actor-e1054.exe. No weights, GPU or network.
Only routing and projected demand are measured. Dense attention, action
addresses, history and gradients stay outside this CPU experiment.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import struct
import subprocess
import sys
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from actor_pressure import RECEIPT
import curve_replay
from dual_report import require
import snapshot_delta
from span_window import _bind


EXE = Path('.neural/actor-e1054.exe')
PIN = '1aa65ed990c7126c707e2cdb174a8303e4ec1f2750ba43155943eb7aade80980'
# Only the wide portion of inference.bucket(compact=True) through 384 rows.
WIDE = {(160, 32): (64, 96, 128, 192, 256, 384), (192, 64): (64, 128, 192, 256, 384)}
# Projected FP32 pieces and two blocks of BF16 keys and values, width 192.
BYTES = 4*192 + 2*2*2*192
# Piece linear, send, receive and both K/V linears. No attention or heads.
MACS = (28 + 2*48 + 4*192)*192


def build(folder, tests=False):
    exe = Path(folder).absolute()/'actor_inbox.exe'
    subprocess.run(['rustc', '--edition', '2024', '-C', 'codegen-units=1', '-O',
                    *(['--test'] if tests else []), HERE/'actor_inbox.rs', '-o', exe],
                   cwd=folder, check=True)
    return exe


def tasks(attempt, iteration):
    """Use both seats of both E1027 streams at the same update on each device."""
    raw = (attempt/'cache.verified.json').read_bytes()
    require(sha256(raw).hexdigest() == RECEIPT, 'Expected E1027 terminal receipts')
    require(iteration in (16, 120), 'Unexpected E1065 update')
    stems = tuple(f'lane{i}/{iteration:04d}' for i in (0, 1))
    for device in json.loads(raw)['devices']:
        job = device['job']
        prefix = f'.neural/{job}/'
        wanted = {stem+ext for stem in stems
                  for ext in ('.json', '.choices.json', '.ready.json', '.audit.json')}
        files, source = {}, {}
        with snapshot_delta._input(attempt/(job+'.tar.gz'), source=source) as stream:
            require(source['source_sha256'] == device['archive'], 'Terminal archive changed')
            with tarfile.open(fileobj=stream, mode='r|', bufsize=1 << 20) as archive:
                for item in archive:
                    key = item.name.removeprefix(prefix)
                    if item.name.startswith(prefix) and key in wanted:
                        require(item.isfile() and key not in files, 'Invalid tape')
                        with archive.extractfile(item) as data:
                            files[key] = data.read()
                        if files.keys() == wanted:
                            break
        require(files.keys() == wanted, 'Incomplete tape')
        for stem in stems:
            task = curve_replay._task(EXE.absolute(), job, stem, files)
            audit = json.loads(task[-1])
            require(not audit['disputed'] and not audit['replayed'], 'Need an original primary')
            yield task, json.loads(files[stem+'.ready.json'])['upload']['arena']


def demand(n, board, menu, live, updates, decode_ns, route_ns, *, within=False):
    """Even a small overflow sends the entire call through its original path."""
    totals = Counter(calls=1, rows=n)
    if n <= 32:
        return totals
    totals.update(wide_calls=1, wide_rows=n)
    shape = next(((size, b) for (b, a), sizes in WIDE.items() if board <= b and menu <= a
                  for size in sizes if n <= size), None)
    if not shape:
        return totals
    slots = shape[0]*shape[1]
    require(0 <= updates <= live <= slots and live > 0, 'Invalid projected rows')
    totals.update(eligible=1, live=live, dense=slots, refresh=updates,
                  decoder_ns=decode_ns, plan_ns=route_ns)
    for fraction in (2, 4, 8):
        cap = slots//fraction
        # Within-call expansion has one reserved zero row for all padding.
        overflow = updates + int(within) > cap
        # Dense overflow still populates each seat's cache. Use the same cap
        # and whole-frame fallback for a padding-only control (no reuse).
        prefix = f'div{fraction}_'
        totals.update({prefix+'overflow': int(overflow), prefix+'slots': slots if overflow else cap,
                       prefix+'uncached_slots': slots if live > cap else cap,
                       prefix+'reuse': 0 if overflow else live-updates,
                       prefix+'plan_bytes': 0 if overflow else updates*12})
    return totals


class Capture:
    """Pass the original stream to the sealed checker and a CPU planner."""
    def __init__(self, reader, proc, counts, within):
        self.within = within
        self.reader, self.proc, self.counts = reader, proc, counts
        self.shape = None

    def read(self, size):
        data = self.reader.read(size)
        require(len(data) == size, 'Short frame')
        self.proc.stdin.write(data)
        if self.shape is None:
            _, _, self.shape, _ = struct.unpack('<4I', data)
        else:
            if self.shape:
                self.proc.stdin.flush()
                row = list(map(int, self.proc.stdout.readline().split()))
                require(len(row) == 7 and row[0] == self.shape, 'Unexpected plan')
                self.counts.update(demand(*row, within=self.within))
            self.shape = None
        return data


def measure(exe, task, arena, *, within=False):
    counts = Counter()
    with subprocess.Popen([exe] + (['--within'] if within else []), stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        def check(reader, *rest):
            return curve_replay.check_frames(Capture(reader, proc, counts, within), *rest)
        try:
            checked = _bind(curve_replay.replay, check_frames=check)(task)
            proc.stdin.close()
            require(proc.wait(timeout=10) == 0 and not proc.stdout.read(1), 'Incomplete planner')
        finally:
            if proc.poll() is None:
                proc.kill()
    require(counts['calls'] == arena['batches']
            and counts['rows'] == checked['rows'] == arena['neural_steps'], 'Changed dispatch')
    counts.update(games=checked['games'], steps=checked['steps'])
    return counts


def report(attempt, iteration=120, *, within=False):
    require(sha256(EXE.read_bytes()).hexdigest() == PIN, 'Changed Windows actor')
    totals = Counter()
    tapes = {}
    with tempfile.TemporaryDirectory() as folder:
        exe = build(folder)
        for task, arena in tasks(attempt, iteration):
            counts = measure(exe, task, arena, within=within)
            totals.update(counts)
            tapes[task[1]] = counts
    # Price one read per hit and one write per miss. Dense scatter and
    # graph pools are extra. Charge zero savings on tails and dynamic calls.
    if within:
        for k in (2, 4, 8):
            # Charge a full padded inverse map only when routing succeeds.
            totals[f'div{k}_inverse_bytes'] = 4*(totals['dense']-totals[f'div{k}_slots'])*k//(k-1)
        return dict(tapes=tapes, totals=totals, cache_bytes=0)
    return dict(tapes=tapes, totals=totals, cache_bytes=864*192*BYTES,
                cache_traffic_bytes=totals['live']*BYTES,
                saved_board_macs={f'div{k}': (totals['dense']-totals[f'div{k}_slots'])*MACS
                                  for k in (2, 4, 8)})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--round', type=int, choices=(16, 120), default=120)
    parser.add_argument('--within', action='store_true', help='E1082. Share isolated equal rows within a call')
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.round, within=args.within), allow_nan=False))
