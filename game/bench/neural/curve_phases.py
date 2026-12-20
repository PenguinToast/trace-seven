"""Separate waits from work on two uninterrupted Scratch learners per GPU.

From game/ run python -B bench/neural/curve_phases.py ATTEMPT VERIFIED_JSON.
Use the matching curve_results, ordered_curve_results or window_results
report. Recheck terminal archive digests and the duplex clocks. No weights
are loaded. Durations describe elapsed time, not CUDA kernel activity.
"""
import argparse
import json
import math
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results
from dual_report import require
import duplex_clock
import group_clock
import heads_replicates as heads


def measurements(clock, files):
    """Call after duplex_clock.verify. The gates are inside native's timers."""
    for child in clock['runs']:
        lane = f"lane{child['slot']}"
        previous = clock['start']
        events = iter(child['events'])
        for i, block in enumerate(zip(events, events, events, events, strict=True)):
            r, c, l, s = (e['clock'] for e in block)
            actor_wait, learner_wait = block[0]['wait_s'], block[2]['wait_s']
            marker = json.loads(files[f'{lane}/{i:04d}.ready.json'])
            log = marker['log']
            timer = log[-1]
            verified, = (e for e in log if 'verified' in e)
            update, = (e for e in log if 'iteration' in e)
            passes = [e['ppo'] for e in log if 'ppo' in e]
            require(update['iteration'] == i and verified['verified'] == update['games'] == 432
                    and len(passes) == 2 and all(p['choices'] == update['decisions'] for p in passes),
                    'Incomplete verified update or PPO passes')
            raw, credit, staging = (timer[k] for k in ('rollout_s', 'credit_s', 'staging_s'))
            epoch1, epoch2 = timer['epochs_s']
            native, recovery, audit = (verified[k] for k in ('native_s', 'recovery_s', 'audit_s'))
            # Early handoff releases the collector before the primary and
            # independent audit finish. Staging still starts after both.
            ready = block[1]['early']['verified'] if 'early' in block[1] else c
            require(actor_wait <= native and native+recovery+audit <= raw
                    and learner_wait <= l-ready+duplex_clock.EPS and l-ready <= staging+duplex_clock.EPS,
                    'Gate wait exceeds its enclosing timer')

            # Native does not timestamp timer start. Its staging end is no
            # earlier than the learning gate and no later than either the
            # verified boundary plus staging or the receipt minus PPO/save.
            staged = raw+credit+staging
            commit = clock['start']+marker['wall_s']
            low = max(l, previous+staged)
            high = min(r-actor_wait+staged, ready+staging, commit-epoch1-epoch2-timer['save_s'])
            require(low <= high+duplex_clock.EPS, 'Impossible staging window')
            previous = s
            yield dict(collector_gate=c-r, learner_gate=s-l,
                       rollout_raw=raw, rollout_wait=actor_wait, rollout_ex_wait=raw-actor_wait,
                       native_ex_wait=native-actor_wait, recovery=recovery, audit_tail=audit, credit=credit,
                       staging_raw=staging, learner_wait=learner_wait, staging_ex_wait=staging-learner_wait,
                       after_gate_low=low-l, after_gate_high=max(low, high)-l,
                       sweep1=epoch1, sweep2=epoch2, ppo=epoch1+epoch2, save=timer['save_s'])


def summarize(clocks, rows):
    """Sum GPU-seconds across devices, never concurrent child clocks."""
    updates = len(rows)
    wall = {key: sum(c[key] for c in clocks)
            for key in ('seconds', 'rollout_s', 'learning_s', 'overlap_s', 'outside_s', 'games')}
    means = {k: fmean(r[k] for r in rows) for k in rows[0]}
    both = wall['overlap_s']
    partition = dict(collector_only=wall['rollout_s']-both, learner_only=wall['learning_s']-both,
                     both=both, outside=wall['outside_s'])
    require(wall['games'] == 432*updates
            and math.isclose(sum(partition.values()), wall['seconds'])
            and math.isclose(means['collector_gate']*updates, wall['rollout_s'])
            and math.isclose(means['learner_gate']*updates, wall['learning_s']),
            'Mismatched coordinator totals')
    waits = {k: sum(r[k] > .05 for r in rows) for k in ('learner_wait', 'rollout_wait')}
    return dict(updates=updates, games=wall['games'], gpu_seconds=wall['seconds'],
                games_per_gpu_hour=3600*wall['games']/wall['seconds'], partition_s=partition,
                mean_s_per_update=means, waits_over_50ms=waits)


def verified_devices(attempt, verified):
    """Recheck each device once, retaining only one terminal archive at a time."""
    spec = curve_results.study_for(attempt.parent)
    span = spec.root in curve_results.SUSTAINED_ROOTS
    jobs, _ = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=spec)
    for slot, (job, device) in enumerate(zip(jobs, verified['devices'], strict=True)):
        name = job['name']
        require(device['job'] == name and device['slot'] == slot and device['archive'] == receipts[name]
                and device['resumed'] is False, 'Unexpected report or restarted training')
        path = attempt/(name+'.tar.gz')
        files, hashes = heads.read_archive(path, job, receipts[name], extended=True, curve=True)
        if '--window-curve' in job['args']:
            omitted = curve_results.window_reader(name).terminal(path, job, files, hashes)
            require(device['window']['manifest'] == hashes['window.json']
                    and device['window']['omitted_commitments'] == omitted, 'Changed sparse receipts')
        study = json.loads(files['study.json'])
        runs = {lane: dict(stats, wall_s=study['performance'][lane]['wall_s'])
                for lane, stats in device['training'].items()}
        totals = curve_results.timing(study, files, runs, ages=(120, 240) if span else (16, 40),
                                      grouped=spec.root in group_clock.ROOTS, early=spec.root in group_clock.EARLY_ROOTS)
        require(totals and totals == device['totals'], 'Report clock mismatch')
        yield device, study['clock'], files
        del files


def report(attempt, verified):
    devices, clocks, rows = {}, [], []
    for device, clock, files in verified_devices(attempt, verified):
        totals = device['totals']
        updates = list(measurements(clock, files))
        devices[device['job']] = dict(archive=device['archive'], **summarize([totals], updates))
        clocks.append(totals)
        rows.extend(updates)
        del files
    return dict(devices=devices, pooled=summarize(clocks, rows),
                note='Only partition_s is additive. Rollout includes native, recovery and audit tail. '
                     'Staging excluding wait still includes synchronization and gate overhead. '
                     'after_gate_low/high bound mean time from the learning gate to the first PPO pass. '
                     'Training includes startup and shutdown, excludes development panels.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('verified', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, json.loads(args.verified.read_bytes())), indent=2, allow_nan=False))
