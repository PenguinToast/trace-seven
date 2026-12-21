"""E1120. Price E1114 warm event pairs against E1100 updates [4,96).

From the operator game/ directory run actor_ceiling.py E1100_ATTEMPT
[--gpu .neural/dispatch-e1112/gpu.json]. Only reads published files.
A prefix has save clocks, not the terminal release/optimizer gate trace.
Scenario prices are sensitivities, never measured changes in games/hour.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
from math import fsum, isclose, isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_handoff as handoff
from dual_report import digest, require
from native_dispatch import dispatch
import published_window
import sweep_results as sweep


START, END = 4, 96
GAMES = 432
TARGET = GAMES*3600/100000
# Concatenated binary marker hashes, in alternating order. Computed from
# generation five, valid after publication advances only on identical history.
MARKERS = {'sweep-a': 'c13dbd492f89bf3b8adc0d3c2a76b333f90ee61e5dfdae3d0a673cb26e5508f1',
           'sweep-b': '16af8714dcaa9f0bb36a468e6a858cebc9fd8c148982527e6e2c9b5f51a6f0b9'}
# Replayed E1112 on the operator. Fingerprint every non-timer proof field
# plus counts per (bucket, routed), excluding dynamic calls with no graph.
MIX = {'sweep-a': 'af5e194039a4303571b9a2075073eec8812e77054a15c9faffa1553d9444dbc2',
       'sweep-b': 'cfe34e37bdaac15c847d7973db3dda4ab1f896d5979f86b9b9de3f49e6c5b222'}


def prefix(files, name):
    """Recover primary widths only on the pinned zero-repair prefix."""
    stems = [f'lane{i%2}/{i//2:04d}' for i in range(END)]
    raw = [files[k+'.ready.json'] for k in stems]
    require(digest(b''.join(sha256(x).digest() for x in raw)) == MARKERS[name],
            'Changed generation-five prefix')
    markers = list(map(json.loads, raw))
    require(len({m['segment'] for m in markers}) == 1, 'Restarted learner')
    lanes = [Counter(), Counter()]
    for i, (key, m) in enumerate(zip(stems, markers, strict=True)):
        if i < START:
            continue
        log = m['log']
        a = m['upload']['arena']
        choices = files[key+'.choices.json']
        require(not log[0]['disputed'] and not log[0]['replayed']
                and digest(choices) == m['files']['.choices.json'], 'Changed primary choices')
        counts = list(map(len, json.loads(choices)))
        widths = dispatch(counts, 384)
        require(len(counts) == a['games'] == GAMES and a['parallel'] == 384 and a['workers'] == 1
                and (len(widths), sum(widths), max(widths)) == (a['batches'], a['neural_steps'], a['max_batch'])
                and 0 <= a['overlap_work_s'] <= a['inference_s'], 'Unexpected primary timing')
        wide = [n for n in widths if n > 32]
        # overlap_work_s lives inside inference_s. Do not sell time occupied
        # by CPU hashing/recording as potential GPU savings.
        exposed = a['inference_s']-a['overlap_work_s']
        lanes[i%2].update(updates=1, decisions=log[-4]['decisions'], calls=len(widths),
                          rows=sum(widths), wide_calls=len(wide), wide_rows=sum(wide),
                          read=a['read_s'], pack=a['pack_s'], overlap=a['overlap_work_s'],
                          inference_residual=exposed, sample=a['sample_record_s'],
                          ppo=fsum(log[-1]['epochs_s']))
    origin = max(m['wall_s'] for m in markers[START-2:START])
    ends = [m['wall_s']-origin for m in markers[-2:]]
    return lanes, ends


def fraction(need, available):
    return round(100*max(0., need)/available, 3) if available > 0 and need <= available else None


def budget(lanes, ends):
    """Compare best-case propagation with unchanged waits for both lanes.

    Full propagation supposes each saved service second advances the whole
    job one second. With fixed waits each lane advances only its own saves.
    Neither predicts rescheduling or a change in resource contention.
    """
    totals = lanes[0]+lanes[1]
    n, wall = totals['updates'], max(ends)
    require(len(lanes) == len(ends) == 2 and n > 0 and min(ends) > 0, 'Missing paired clocks')
    target = n*TARGET
    need = max(0., wall-target)

    def stage(*keys):
        costs = [fsum(lane[k] for k in keys) for lane in lanes]
        cuts = [fraction(t-target, c) for t, c in zip(ends, costs, strict=True)]
        return dict(seconds_per_update=sum(costs)/n,
                    full_propagation_pct=fraction(need, sum(costs)),
                    fixed_waits_pct=None if None in cuts else max(cuts))

    return dict(updates=n, games=n*GAMES, wall_s=wall, games_h=n*GAMES*3600/wall,
                decisions_s=totals['decisions']/wall, target_s_per_update=TARGET,
                wall_cut_s_per_update=need/n, wall_cut_pct=100*need/wall,
                net_cut_ms_per_wide_call=1000*need/totals['wide_calls'],
                mix={k: totals[k]/n for k in ('calls', 'rows', 'wide_calls', 'wide_rows', 'overlap')},
                stage_cut_for_target={**{k: stage(k) for k in ('read', 'pack', 'sample', 'inference_residual', 'ppo')},
                                      'read_pack': stage('read', 'pack'),
                                      'read_pack_and_inference': stage('read', 'pack', 'inference_residual')})


def scenario(lanes, ends, dimension, units, gross, route):
    """Scale the complete tape delta by calls or by rows, retaining dense fallbacks."""
    n = sum(lane['updates'] for lane in lanes)
    scale = [lane[dimension]/units for lane in lanes]
    # Even a perfect accelerator leaves the host work inside inference.
    saved = [min(gross*s, lane['inference_residual']) - route*s for lane, s in zip(lanes, scale, strict=True)]
    full = max(ends)-sum(saved)
    fixed = max(t-x for t, x in zip(ends, saved, strict=True))
    require(min(full, fixed) > 0, 'Invalid timing scenario')
    # Separate follow-up target if the GPU-only opportunity is insufficient.
    residual = max(0., full-n*TARGET)
    receive = sum(lane['read']+lane['pack'] for lane in lanes)
    return dict(route_s_per_update=route*sum(scale)/n,
                net_s_per_update=sum(saved)/n, full_propagation_games_h=n*GAMES*3600/full,
                fixed_waits_games_h=n*GAMES*3600/fixed,
                full_propagation_gap_s_per_update=residual/n,
                additional_read_pack_cut_pct=fraction(residual, receive),
                min_gross_tape_s_for_target=max(0., max(ends)-n*TARGET)/sum(scale)+route)


def check_pairs(name, proof, pairs):
    """Every static group contributes one cold capture and zero or more warm pairs."""
    groups = {}
    for key, row in pairs.items():
        n, a, b = (row[k] for k in ('warm', 'dense_ms', 'candidate_ms'))
        require(type(n) is int and n >= 0 and all(type(x) in (int, float) and isfinite(x)
                and (x > 0 if n else x == 0) for x in (a, b)), 'Invalid CUDA pair')
        groups[key] = n+1
    fixed = {k: v for k, v in proof.items() if k not in ('route_s', 'elapsed_s', 'decode_s')}
    pin = digest(json.dumps(dict(fixed, groups=groups), sort_keys=True, separators=(',', ':')).encode())
    require(pin == MIX[name], 'Changed E1112 route or per-shape warm coverage')
    require(0 < proof['route_s'] < proof['elapsed_s'] < float('inf')
            and 0 < proof['decode_s'] < proof['elapsed_s'], 'Invalid host timing')


def price(name, record, lanes, ends):
    proof, pairs = record['proof'], record['warm_pairs']
    check_pairs(name, proof, pairs)
    packed, placebo = {}, []
    for key, item in pairs.items():
        ms = item['dense_ms']-item['candidate_ms']
        if key.endswith(', True)'):
            shape = key[2:key.index(')')].replace(', ', 'x')
            packed[shape] = dict(calls=proof['calls'][shape], rows=proof['sizes'][shape],
                                 warm=item['warm'], dense_ms=item['dense_ms'],
                                 candidate_ms=item['candidate_ms'], saved_ms=ms)
        else:
            placebo.append(ms)
    # Price actual warm pairs in their observed proportions. Never credit
    # dense vs dense differences, dynamic calls or untimed first captures.
    gross = fsum(r['saved_ms'] for r in packed.values())/1000
    baseline = fsum(r['dense_ms'] for r in packed.values())/1000
    noise = fsum(map(abs, placebo))/1000
    host = proof['route_s']
    net = gross-host
    rows = proof['rows']-proof['sizes']['narrow']
    calls = record['frames']-proof['calls']['narrow']
    changed = record['sampling']['changed']
    maxima = record['max_logit_value_memory_belief']
    require('4090' in record['device'] and len(maxima) == 4
            and set(changed) <= {'dense_vs_recorded', 'candidate_vs_recorded', 'candidate_vs_dense'}
            and all(type(n) is int and 0 < n <= proof['rows'] for n in changed.values())
            and all(isfinite(x) and x >= 0 for x in maxima)
            and bool(record['drift_frames']) == any(maxima)
            and record['exact'] is (not any(maxima) and not changed), 'Inconsistent replay parity')
    if not record['exact']:
        verdict = 'reject_drift'
    elif net <= 0:
        verdict = 'no_route_payback'
    elif net <= noise:
        verdict = 'within_fallback_variation'
    else:
        verdict = 'test_integrated'
    return dict(verdict=verdict, changed=changed, drift_frames=record['drift_frames'],
                packed=packed, wide_calls=calls, wide_rows=rows, uploaded_bytes=proof['route_bytes'],
                warm_packed_calls=sum(v['warm'] for v in packed.values()),
                dense_s=baseline, saved_gpu_s=gross, route_s=host, net_s=net,
                break_even_gpu_pct=100*host/baseline, dense_control_abs_delta_s=noise,
                conditional={k: scenario(lanes, ends, k, units, gross, host)
                             for k, units in [('wide_calls', calls), ('wide_rows', rows)]})


def decode(raw):
    """Recheck the sealed handoff envelope. Sorted JSON may reorder the timing sum."""
    data = raw['results']
    require(raw['package'] == handoff.PIN, 'Changed replay package')
    summary = handoff.summary(data)
    if 'skipped' in summary or 'incomplete' in summary.values():
        return None
    for name in handoff.SCHEDULE:
        saved, actual = raw['summary'][name], summary[name]
        require(all(isclose(saved[k], actual[k], rel_tol=1e-12) for k in ('dense_ms', 'candidate_ms'))
                and all(saved[k] == actual[k] for k in ('exact', 'changed', 'warm')), 'Changed handoff summary')
    return data


def report(attempt, gpu=None):
    jobs, course, scripts = sweep._inputs(attempt)
    devices = {}
    data = decode(json.loads(gpu.read_bytes())) if gpu else None
    for job in jobs:
        name = job['name']
        files, manifest, sha = published_window.read(attempt, job)
        review = sweep._review(files, manifest, job, course, scripts)
        require(review['updates'] >= END, 'Need generation five or later')
        lanes, ends = prefix(files, name)
        del files
        devices[name] = dict(source=sha, prefix=MARKERS[name], measured=budget(lanes, ends))
        if data:
            devices[name]['replay'] = price(name, data[name], lanes, ends)
    require(set(devices) == set(MARKERS), 'Missing E1100 job')
    decision = 'no_replay' if not gpu else 'incomplete'
    if data:
        both = all(d['replay']['verdict'] == 'test_integrated' for d in devices.values())
        decision = 'test_integrated' if both else 'hold'
    return dict(decision=decision, devices=devices,
                note='Baseline clocks are measured. Stage cuts and speed changes are scenarios. '
                     'The prefix lacks gate clocks. Full propagation credits each saved second once. '
                     'With waits fixed, each lane keeps its own savings. Null means infeasible. '
                     'Inference residual includes host and transfer costs. '
                     'Transfers assume unchanged mix within wide calls or rows, no contention change, '
                     'and serial routing. Extra read and pack cuts assume full propagation. '
                     'Dense control variation is a heuristic with no confidence level. '
                     'Exact paired benefit warrants an integrated trial only.')


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--gpu', type=Path)
    print(json.dumps(report(**vars(cli.parse_args())), allow_nan=False))
