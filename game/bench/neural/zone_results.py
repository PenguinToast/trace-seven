"""Verify E274 logs offline, with no package execution or model loading.

From game/ run python -B bench/neural/zone_results.py .neural/cloud-zone-e274/attempt-...
Optionally specify --controller PATH to the original dual controller log.
Both devices reuse their own verified games. Timing ratios include staging,
exclude capture and dense probe, and exclude the two instrumented replays.
"""
import argparse
import json
import math
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
import zone_plan
from dual_report import require

ARMS = ('padding', 'joint')
PHASES = ('gather', 'inputs', 'lookup', 'pieces', 'backbone', 'memory', 'readout',
          'loss', 'backward', 'clip', 'adam')
CLOCK = {'arm', 'exact', 'state_sha256', 'metrics', 'clock', 'updates', 'observed_s',
         'between_ms', 'phase_ms'}


def check_clock(row, reference, updates):
    require(row['clock'] == 'cuda' and type(row['updates']) is int and row['updates'] == updates
            and [row['state_sha256'], row['metrics']] == reference[:2],
            'Different state or partial clock replay')
    phases, gap = row['phase_ms'], row['between_ms']
    require(set(phases) == set(PHASES) and all(map(index.positive, phases.values()))
            and type(gap) in (int, float) and math.isfinite(gap) and gap >= 0
            and index.positive(row['observed_s'])
            and sum(phases.values()) + gap <= 1020 * row['observed_s'],
            'Missing or inconsistent CUDA intervals')
    return {k: row[k] for k in ('phase_ms', 'observed_s', 'between_ms')}


def benchmark(rows, slot, checkpoint):
    require(len(rows) == 14, 'Expected three pairs, two clocks and warm summary')
    source = index.capture(rows[:5], slot, checkpoint)
    require(source['matches_moves_capture'], 'Changed historical Scratch capture')
    reference = None
    samples = {k: [] for k in ARMS}
    clocks = {}
    for i, row in enumerate(rows[5:-1]):
        arm = ARMS[(slot + i + i//2) % 2]
        fields = (index.PREFILL_FIELDS if i < 6 else CLOCK) | ({'joint'} if arm == 'joint' else set())
        require(row.keys() == fields and row['arm'] == arm and row['exact'] is True,
                'Wrong arm, schedule, fields or exactness')
        if i < 6:
            require(row['cold'] is (i < 2) and row['ppo_prefill'] is True and type(row['peak_mib']) is int,
                    'Changed repeat or prefill')
            key = index.trial(row, source, True)
            if reference is None:
                reference = key
                require(index.fingerprint(key[:2]) == index.MOVES[slot][1], 'Changed historical dense update')
                updates = sum(math.ceil(m['padding']['steps']['allocated']/source['batch']) for m in key[1])
                board = sum(m['padding']['board']['allocated'] for m in key[1])
                # Frozen v6 table has 613 playable prints, zero and 128 detached sentinels.
                coverage = dict(calls=updates, reads=2*updates, rows=board, pairs=updates*742*32)
            require(reference == key and not any(row['max_abs_delta'].values()),
                    'Different metrics, parameters, optimizer or probe')
            samples[arm].append(row)
        else:
            clocks[arm] = check_clock(row, reference, updates)
        if arm == 'joint':
            require(row['joint'] == coverage and all(type(n) is int for n in row['joint'].values()),
                    'Incomplete joint coverage')

    times = {a: median(t['seconds'] for t in trials[1:]) for a, trials in samples.items()}
    speedup = times['padding']/times['joint']
    require(rows[-1] == dict(warm_s=times, speedup=speedup), 'Wrong warm summary')
    arms = {}
    for arm, (cold, *warm) in samples.items():
        arms[arm] = dict(cold_s=cold['seconds'], warm_seconds=[r['seconds'] for r in warm],
                         seconds=times[arm], prep_s=median(t['prep_s'] for t in warm),
                         epochs_s=[median(col) for col in zip(*(t['epochs_s'] for t in warm), strict=True)],
                         peak_mib=max(t['peak_mib'] for t in samples[arm]), clock=clocks[arm])
    return dict(slot=slot, source=source, arms=arms, joint=coverage, exact=True,
                state_sha256=reference[0], metrics=reference[1],
                **{k + '_sha256': v for k, v in zip(index.VECTOR, reference[2:], strict=True)},
                speedup=speedup, time_saved_pct=100*(1 - 1/speedup),
                paired_speedups=[a/b for a, b in zip(arms['padding']['warm_seconds'],
                                                     arms['joint']['warm_seconds'], strict=True)])


def report(attempt, controller=None):
    pins = zone_plan.verify(attempt.parent)
    spec, _, files = zone_plan.read_plan(attempt.parent)
    names = [job['name'] for job in spec['jobs']]
    hashes = index.receipts(controller or attempt/'campaign.log', attempt, zone_plan.LAUNCH, names)
    devices = []
    for slot, name in enumerate(names):
        checkpoint = files[index.SOURCE + ('/0000.pt' if slot else '.pt')]
        result = benchmark(index.records(attempt, name, hashes[name]), slot, checkpoint)
        devices.append(dict(job=name, archive_sha256=hashes[name], **result))
    return dict(attempt=attempt.name, pins=pins, devices=devices)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), indent=2, allow_nan=False))
