"""E1065. Replay real primary batch shapes to interpret E1061 microtimings.

Use -IB numeric_demand.py E1027_ATTEMPT on the CPU operator. With --timing
supply the JSON output of numeric_lookup.py --cuda. These are potential
actor savings only, assuming no overlap or additional costs. No training.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
import math
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_results as course
import curve_replay
from dual_report import require
from inference import bucket
from numeric_lookup import SHAPES
import published_window
from span_window import _bind


ACTOR = Path('.neural/actor-e1054.exe')
PIN = '1aa65ed990c7126c707e2cdb174a8303e4ec1f2750ba43155943eb7aade80980'
SAMPLE = (16, 120)


class Capture:
    def __init__(self, src):
        self.src = src
        self.frame = None
        self.batches = Counter()
        self.real = self.voluntary = 0

    def read(self, size):
        raw = self.src.read(size)
        if self.frame is None:
            self.frame = struct.unpack('<4I', raw)
            return raw
        _, total, n, done = self.frame
        self.frame = None
        offset = done*16
        boards = menus = 0
        for _ in range(n):
            _, length, b, m = struct.unpack_from('<IIhh', raw, offset)
            boards, menus = max(boards, b), max(menus, m)
            self.real += 48+28*b+32*m
            self.voluntary += int(m > 1)
            offset += 8+2*length
        require(offset == total == len(raw), 'Truncated compact frame')
        if n:
            self.batches[(n, boards, menus)] += 1
        return raw


def roll(task):
    frames = []
    def capture(src, *rest):
        meter = Capture(src)
        frames.append(meter)
        return curve_replay.check_frames(meter, *rest)
    counts = _bind(curve_replay.replay, check_frames=capture)(task)
    meter, = frames
    require(counts['rows'] == sum(s[0]*k for s,k in meter.batches.items())
            and counts['games'] == 432, 'Wrong shape stream')
    return counts, meter


def summarize(frames, games, timing=None):
    eligible = Counter()
    fallback = 0
    total = 0
    useful = 0
    for (n,b,a), count in frames.items():
        key = bucket(n,b,a,compact=True)
        if key is None:
            fallback += count
            continue
        require(key in SHAPES, 'Unknown compact shape')
        eligible[key] += count
        useful += count*n
        total += count*key[0]*(48+key[1]*28+key[2]*32)
    require(games > 0 and useful > 0, 'No eligible frames')
    out = dict(graph_calls=sum(eligible.values()), fallback_calls=fallback, covered_rows=useful,
               padded_fields=total, fields_per_game=total/games,
               padded_rows=sum(s[0]*n for s,n in eligible.items()),
               shape_counts=[[*s,n] for s,n in sorted(eligible.items())])
    if timing is not None:
        require(isinstance(timing, dict) and type(timing.get('device')) is str
                and timing['device'].strip().lower() not in ('', 'cpu')
                and timing.get('timing') == 'CUDA event us per operand triple'
                and isinstance(timing.get('rows'), list) and len(timing['rows']) == 2*len(SHAPES),
                'Expected complete CUDA microbenchmark')
        for row in timing['rows']:
            require(isinstance(row, dict) and row.get('distribution') in ('sweep', 'sparse')
                    and isinstance(row.get('shape'), (list, tuple))
                    and all(type(x) is int for x in row['shape'])
                    and row.get('bits_match') is True, 'Missing parity or timing evidence')
            delta = row.get('median_saved_us')
            require(type(delta) in (int, float) and math.isfinite(delta), 'Invalid timing delta')
        out['device'] = timing['device']
        out['estimated_savings_ms_per_game'] = {}
        for distribution in ('sweep', 'sparse'):
            values = {tuple(r['shape']): r['median_saved_us'] for r in timing['rows']
                      if r['distribution'] == distribution}
            require(set(values) == set(SHAPES), 'Missing parity or timing evidence')
            gain = sum(n*values[shape] for shape,n in eligible.items())
            require(math.isfinite(gain), 'Nonfinite total timing delta')
            out['estimated_savings_ms_per_game'][distribution] = gain/(1000*games)
    return out


def run(attempt, timing=None):
    require(sha256(ACTOR.read_bytes()).hexdigest() == PIN, 'Wrong local simulator')
    jobs, config, scripts = course._inputs(attempt)
    for job in jobs:
        files, window, archive = published_window.read(attempt, job)
        course._review(files, window, job, config, scripts)
        frames, totals, markers = Counter(), Counter(), {}
        for i in SAMPLE:
            for lane in course.LANES:
                stem = f'{lane}/{i:04d}'
                task = curve_replay._task(ACTOR, job['name'], stem, files)
                audit = json.loads(task[-1])
                require(not audit['replayed'] and not audit['disputed'], 'Select primary traces only')
                proof, meter = roll(task)
                frames.update(meter.batches)
                totals.update(games=proof['games'], steps=proof['steps'], rows=proof['rows'],
                              voluntary=meter.voluntary, real_fields=meter.real)
                markers[stem] = sha256(files[stem+'.ready.json']).hexdigest()
        summary = summarize(frames, totals['games'], timing)
        print(json.dumps(dict(job=job['name'], archive=archive, markers=markers, **totals, **summary),
                         allow_nan=False), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--timing', type=Path)
    args = parser.parse_args()
    run(args.attempt.absolute(), json.loads(args.timing.read_bytes()) if args.timing else None)
