"""E1074. How much can optimizing narrow inference recover on E1027?

From the operator game directory run python -IB bench/neural/actor_pressure.py
ATTEMPT with both original local terminal archives and cache.verified.json.
Use the entire uninterrupted clocks, including warmup and both crossover arms.
No per-frame timestamps exist. Split calls only at observed release boundaries.
"""
import argparse
from collections import Counter
from dataclasses import replace
import hashlib
import json
from math import fsum, isclose, isfinite
from pathlib import Path
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_overlap import partition
import cloud_ceiling as gates
from curve_phases import measurements
from dual_report import require
import duplex_clock
from gate_activity import classify
from native_dispatch import dispatch
import snapshot_delta


RECEIPT = '144c3f735f5cbdf1fa975965cdfe4086cf173e25e7b677698e9bcc8d9567f01f'
TAPES = ('.provisional.json', '.disputed.json', '.choices.json')
PHASES = ('play', 'ppo+play', 'uncertain')


def inputs(path, job, sha):
    """Read one pinned archive. Retain only lengths, clocks and marker bytes."""
    prefix = f'.neural/{job}/'
    files, lengths, source = {}, {}, {}
    with snapshot_delta._input(path, source=source) as stream:
        require(source['source_sha256'] == sha, 'Changed E1027 archive')
        with tarfile.open(fileobj=stream, mode='r|', bufsize=1 << 20) as archive:
            for item in archive:
                if not item.name.startswith(prefix):
                    continue
                key = item.name[len(prefix):]
                if key == 'study.json' or key.endswith(('.ready.json', *TAPES)):
                    require(item.isfile() and key not in files and key not in lengths, 'Duplicate evidence')
                    with archive.extractfile(item) as data:
                        if key.endswith(TAPES):
                            lengths[key] = list(map(len, json.load(data)))
                        else:
                            files[key] = data.read()
    return files, lengths


def widths(stem, lengths, arena, handoff):
    """Check original dispatch, including before any repair of an individual tape."""
    require(stem+'.choices.json' in lengths, 'Missing accepted choices')
    games = next(lengths[stem+ext] for ext in TAPES if stem+ext in lengths)
    sizes = dispatch(games, 384)
    require(arena['workers'] == 1 and arena['parallel'] == 384 and arena['games'] == len(games) == 432
            and (arena['batches'], arena['neural_steps'], arena['max_batch'])
            == (len(sizes), sum(sizes), max(sizes)), 'Wrong primary dispatch')
    cut = next((i for i, n in enumerate(sizes) if n <= 32), len(sizes))
    tail = sizes[cut:]
    require((handoff['released_at'], handoff['tail_frames'], handoff['tail_rows'])
            == (tail[0] if tail else 0, len(tail), sum(tail)), 'Wrong handoff')
    return sizes[:cut], tail


def pressure(parts):
    """Count each wall interval once, even when two actors are active."""
    totals = {p: Counter() for p in PHASES}
    for a, b, label in parts:
        actors = [k for k in label.split('+') if k in ('wide', 'tail')]
        if actors:
            totals[classify(label)]['+'.join(sorted(actors))] += b-a
    return totals


def seconds(parts, start, end):
    """One *actor's* concurrent time. Another actor may also use this wall."""
    times = Counter()
    for a, b, label in parts:
        if a >= end:
            break
        if b > start:
            times[classify(label)] += min(b, end)-max(a, start)
    require(times.keys() <= set(PHASES) and isclose(fsum(times.values()), end-start),
            'Incomplete actor coverage')
    return times


def cost_bounds(cost, capacity, total):
    """Extremes given no within-update timestamps for this cost."""
    require(0 <= cost <= total and 0 <= capacity <= total+1e-7, 'Impossible actor cost')
    return max(0., cost-(total-min(capacity, total))), min(cost, capacity)


def accelerate(step, cost, fraction, *, wide_first):
    """Fixed cut of one cost. Earlier release can only help the other actor.

    Both extremes end the primary after the same total work relative to its
    start. Spending the reduction on wide first gives the earliest possible
    handoff, and on tail first the latest. Replay propagates both effects.
    """
    require(0 <= fraction <= 1, 'Invalid reduction')
    low, high = cost_bounds(cost, step.collector, step.collector+step.tail)
    wide = high if wide_first else low
    return replace(step, collector=max(0., step.collector-fraction*wide),
                   tail=max(0., step.tail-fraction*(cost-wide)))


def replay(steps, shut, observed, costs, overlap):
    """Keep all other work and dependencies, including independent verification."""
    base = gates.elapsed(steps, shut)
    require(abs(observed-base) < 2, 'Gate replay did not match')
    scale = len(steps)*432*3600

    def rate(rows=steps, **kw):
        return round(scale/(observed + gates.elapsed(rows, shut, **kw) - base))

    rates = dict(observed=rate(), half_tail=rate(tail=.5), free_tail=rate(tail=0.),
                 wide_minus_10pct=rate(collector=.9), wide_minus_20pct=rate(collector=.8))
    for key in ('read_pack', 'inference'):
        rates['half_'+key] = [
            rate([accelerate(s, c[key], .5, wide_first=first)
                  for s, c in zip(steps, costs, strict=True)]) for first in (False, True)]
    for phase in ('play', 'ppo+play'):
        # Freeze the original classification. Faster execution could otherwise
        # move a frame across the other learner's PPO boundary.
        rates['half_actor_during_'+phase] = rate([
            replace(s, collector=s.collector-.5*wide[phase], tail=s.tail-.5*tail[phase])
            for s, (wide, tail) in zip(steps, overlap, strict=True)])
    target = scale/100000
    low, high = 0., 1.
    for _ in range(28):
        cut = (low+high)/2
        if observed+gates.elapsed(steps, shut, collector=1-cut)-base <= target:
            high = cut
        else:
            low = cut
    return dict(observed_s=observed, replay_s=base, games_h=rates,
                wide_cut_pct_for_100k=round(100*high, 2) if high < 1 else None)


def analyze(clock, files, lengths):
    steps, shut = gates.extract(clock)
    parts = partition(clock, measurements(clock, files))
    costs, overlap = [], []
    bins = {k: Counter() for k in ('1-8', '9-32', '33-63', '64-127', '128-255', '256-384')}
    bounds = {k: {p: Counter() for p in (*PHASES, 'wide', 'tail')}
              for k in ('read_pack', 'inference')}
    for i, step in enumerate(steps):
        stem = f'lane{i%2}/{i//2:04d}'
        r, c = clock['runs'][i%2]['events'][4*(i//2):4*(i//2)+2]
        handoff = c['early']
        actor = json.loads(files[stem+'.ready.json'])['upload']['arena']
        calls = widths(stem, lengths, actor, handoff)
        spans = (seconds(parts, r['clock'], c['clock']),
                 seconds(parts, c['clock'], max(c['clock'], handoff['primary_end'])))
        overlap.append(spans)
        for widths_at_gate, times in zip(calls, spans, strict=True):
            # A mixed gate could contain any number of calls from either
            # phase. Do not distribute by time or infer calls from GPU polls.
            known = next(iter(times)) if len(times) == 1 else 'mixed'
            for width, count in Counter(widths_at_gate).items():
                band = next(k for k in bins if width <= int(k.split('-')[1]))
                bins[band].update(calls=count, rows=width*count,
                                  **{known+'_calls': count, known+'_rows': width*count})
        run = step.collector+step.tail
        require(all(isfinite(actor[k]) and actor[k] >= 0 for k in
                    ('read_s', 'pack_s', 'inference_s', 'sample_record_s', 'seconds'))
                and actor['read_s']+actor['pack_s']+actor['inference_s']+actor['sample_record_s']
                <= actor['seconds'] <= run, 'Invalid primary timers')
        cost = dict(read=actor['read_s'], pack=actor['pack_s'], inference=actor['inference_s'],
                    read_pack=actor['read_s']+actor['pack_s'], actor=run)
        costs.append(cost)
        capacity = dict(spans[0]+spans[1], wide=step.collector, tail=step.tail)
        for key, groups in bounds.items():
            for phase, aggregate in groups.items():
                lo, hi = cost_bounds(cost[key], capacity.get(phase, 0.), run)
                aggregate.update(low_s=lo, high_s=hi)
    return dict(gates=replay(steps, shut, clock['seconds'], costs, overlap),
                calls=bins, wall_s=pressure(parts), cost_bounds=bounds,
                actor_s={k: fsum(row[k] for row in costs) for k in costs[0]})


def report(attempt):
    raw = (attempt/'cache.verified.json').read_bytes()
    require(hashlib.sha256(raw).hexdigest() == RECEIPT, 'Expected verified E1027 report')
    results = {}
    for slot, device in enumerate(json.loads(raw)['devices']):
        job = device['job']
        require(device['slot'] == slot and device['resumed'] is False, 'Wrong E1027 assignment')
        files, lengths = inputs(attempt/(job+'.tar.gz'), job, device['archive'])
        clock = json.loads(files['study.json'])['clock']
        require(duplex_clock.verify(clock, files, device['training'], rounds=240, early=True)
                == device['totals'], 'Changed E1027 clocks')
        results[job] = analyze(clock, files, lengths)
    return results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False))
