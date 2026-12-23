"""E398 paired Scratch development curves, without deserializing external weights.

From game/: python -B bench/neural/curve_results.py ATTEMPT [--controller LOG].
The trial worker checks the optimizer and teacher-free transfer. This reader
pins the attempts and verifies all training receipts, checkpoints and panels.
"""
import argparse
from dataclasses import replace
from hashlib import sha256
import json
import math
from pathlib import Path, PurePosixPath
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bounded_replicates import PEER_GROUPS, RANGE_ROOT, SPAN_ROOT, SUSTAINED_ROOTS
from dual_report import digest, require
import duplex_clock
from duplex_evidence import verify_lane
from duplex_results import pooled
import group_clock
import heads_replicates as heads
from horizon_spec import HORIZON
from link_replicates import points
from panel_pair_results import _hits, checked_panel
from queue_horizon import SCRIPTS
from scorecard import FINAL


LANES = ('lane0', 'lane1')


def panel_paths(mid, end):
    require((mid, end) in ((16, 40), (120, 240)), 'Unsupported evaluation schedule')
    return {'direct': 'scratch.pt', **{f'{lane}-{n}': f'{lane}/{n-1:04d}.pt'
                                       for n in (end, mid) for lane in LANES}}


PATHS = panel_paths(16, 40)


def window_reader(name):
    """Select the same terminal proof for the phase and transfer reports."""
    if name in heads.RANGE_JOBS:
        import range_results as reader
    elif name in heads.SUSTAINED_JOBS:
        import span_results as reader
    else:
        import window_results as reader
    return reader


def protocol(plan):
    # The plain sample control is the stock two-pass no-prefill worker.
    require(plan.ROUNDS == 40 and tuple(plan.SEEDS) == ('curve-a', 'curve-b'), 'Changed duration study')
    return replace(HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS,
                   seeds=plan.SEEDS, arms={k: {} for k in LANES}, manifest=plan.PLAN, launch=plan.LAUNCH)


def study_for(root):
    """Match the trusted deployment before reading phase or transfer measurements."""
    import curve_plan
    if root.name == curve_plan.TARGET.name:
        return protocol(curve_plan)
    import ordered_curve_results
    if root.name == ordered_curve_results.PROTOCOL.root:
        return ordered_curve_results.PROTOCOL
    if root.name == 'cloud-warm-e475':
        import warm_results
        return warm_results.protocol()
    if root.name in PEER_GROUPS:
        import peer_results
        return peer_results.protocol(PEER_GROUPS[root.name])
    if root.name == SPAN_ROOT:
        import span_results
        return span_results.protocol()
    if root.name == RANGE_ROOT:
        import range_results
        return range_results.protocol()
    if root.name == 'cloud-switch-e546':
        import switch_results
        return switch_results.protocol()
    if root.name == 'cloud-late-e834':
        import late_results
        return late_results.protocol()
    if root.name == 'cloud-circuit-e851':
        import circuit_results
        return circuit_results.protocol()
    if root.name == 'cloud-grow-e1201':
        import grow_results
        return grow_results.protocol()
    if root.name == 'cloud-traverse-e1343':
        import traverse_results
        return traverse_results.protocol()
    if root.name == 'cloud-voyage-e1505':
        import voyage_results
        return voyage_results.protocol()
    if root.name == 'cloud-line-e1534':
        import line_results
        return line_results.protocol()
    if root.name == 'cloud-advance-e1442':
        import advance_results
        return advance_results.protocol()
    if root.name == 'cloud-summit-e1293':
        import summit_results
        return summit_results.protocol()
    if root.name == 'cloud-ascent-e1268':
        import ascent_results
        return ascent_results.protocol()
    if root.name == 'cloud-reach-e1239':
        import reach_results
        return reach_results.protocol()
    if root.name == 'cloud-sustain-e1148':
        import sustain_results
        return sustain_results.protocol()
    if root.name == 'cloud-sweep-e1100':
        import sweep_results
        return sweep_results.protocol()
    if root.name == 'cloud-cache-e1027':
        import cache_results
        return cache_results.protocol()
    if root.name == 'cloud-route-e1174':
        import route_results
        return route_results.protocol()
    if root.name == 'cloud-lag-e1165':
        import lag_results
        return lag_results.protocol()
    if root.name == 'cloud-cadence-e1304':
        import cadence_results
        return cadence_results.protocol()
    if root.name == 'cloud-outlook-e1351':
        import outlook_results
        return outlook_results.protocol()
    if root.name == 'cloud-unroll-e1278':
        import unroll_results
        return unroll_results.protocol()
    if root.name == 'cloud-sequence-e1276':
        import sequence_results
        return sequence_results.protocol()
    if root.name == 'cloud-stitch-e1259':
        import stitch_results
        return stitch_results.protocol()
    if root.name == 'cloud-age-e1115':
        import age_results
        return age_results.protocol()
    if root.name == 'cloud-placement-e1056':
        import placement_results
        return placement_results.protocol()
    if root.name == group_clock.CONTEXT:
        import context_results
        return context_results.protocol()
    if root.name == 'cloud-anchor-e1010':
        import anchor_results
        return anchor_results.protocol()
    if root.name == 'cloud-tempo-e983':
        import tempo_results
        return tempo_results.protocol()
    if root.name == 'cloud-forecast-e907':
        import forecast_results
        return forecast_results.protocol()
    if root.name == 'cloud-credit-e991':
        import credit_results
        return credit_results.protocol()
    if root.name == 'cloud-stride-e900':
        import stride_results
        return stride_results.protocol()
    if root.name == 'cloud-relay-e859':
        import relay_results
        return relay_results.protocol()
    if root.name == group_clock.FRONTIER:
        import frontier_results
        return frontier_results.protocol()
    if root.name == group_clock.STREAM:
        import stream_curve_results
        return stream_curve_results.protocol()
    if root.name == group_clock.INTERACTION:
        import interaction_results
        return interaction_results.protocol()
    if root.name == group_clock.MENU_COST:
        import menu_cost_results
        return menu_cost_results.protocol()
    if root.name == group_clock.BALANCE:
        import balance_results
        return balance_results.protocol()
    if root.name == group_clock.MECHANICS:
        import mechanics_results
        return mechanics_results.protocol()
    if root.name == group_clock.SHARED_RETRY:
        import shared_retry_plan
        import shared_results
        return shared_results.protocol(study=shared_retry_plan, root=root.name)
    if root.name == group_clock.SHARED:
        import shared_results
        return shared_results.protocol()
    if root.name == group_clock.TILING:
        import tiling_results
        return tiling_results.protocol()
    if root.name == group_clock.BASELINE:
        import baseline_results
        return baseline_results.protocol()
    if root.name == group_clock.PHASE:
        import phase_weight_results
        return phase_weight_results.protocol()
    if root.name == group_clock.ROOT:
        import group_results
        return group_results.protocol()
    if root.name == 'cloud-soft-e484':
        import soft_results
        return soft_results.protocol()
    if root.name == 'cloud-pairing-e494':
        import pairing_results
        return pairing_results.protocol()
    if root.name == 'cloud-mix-e465':
        import mix_results
        return mix_results.protocol()
    if root.name == 'cloud-order-e521':
        import order_results
        return order_results.protocol()
    if root.name == 'cloud-trace-e513':
        import trace_results
        return trace_results.protocol()
    if root.name == 'cloud-tail-e455':
        import tail_results
        return tail_results.protocol()
    import window_results
    spec = window_results.protocol()
    require(root.name == spec.root, 'Unknown training curve')
    return spec


def compare(panels, recorded, seeds, *, ages=(16, 40)):
    """Recompute all worker contrasts and add the Medium + Guarded subset."""
    direct = panels['direct']
    m, e = map(str, ages)
    late = m+'_to_'+e
    expected, rows = {key: {} for key in (m, e, late)}, []
    for lane, seed in zip(LANES, seeds, strict=True):
        mid, end = panels[lane+'-'+m], panels[lane+'-'+e]
        comparisons = {m: (direct, mid), e: (direct, end), late: (mid, end)}
        for key, pair in comparisons.items():
            expected[key][lane] = list(heads.compare(*pair))
        gains = [heads.compare(*pair, field=True) for pair in comparisons.values()]
        for first, last, primary in zip(*gains, strict=True):
            rows.append(dict(lane=lane, seed=seed, seat=primary['seat'], opponent=primary['opponent'],
                             games=primary['games'], direct=first['before'],
                             **{'at'+m: primary['before'], 'at'+e: primary['after'], **points(primary),
                                'from_direct_'+m: points(first), 'from_direct_'+e: points(last)}))
    require(expected == recorded, 'Changed paired outcomes or contrast direction')
    return rows


def timing(study, files, runs, *, ages=(16, 40), grouped=False, early=False):
    """Exclude restarted launches, even if all updates finished before the restart."""
    paths, end = panel_paths(*ages), ages[1]
    clock = study['clock']
    children = clock['runs']
    starts = [c['start_iteration'] for c in children]
    require(clock['mode'] == 'overlap' and len(starts) == 2 and study['resumed'] is any(starts)
            and all(type(k) is int and 0 <= k <= end for k in starts) and starts[0]-starts[1] in (0, 1)
            and all(c['slot'] == i and c['end_iteration'] == end for i, c in enumerate(children)),
            'Changed resume status or incomplete learner')
    require(type(grouped) is bool and type(early) is bool and (grouped or not early), 'Invalid panel schedule')
    if grouped:
        require(tuple(paths) == group_clock.NAMES, 'Unexpected grouped evaluation ages')
        return group_clock.timing(study, files, runs, early=early)
    previous = clock
    for label, panel in zip(paths, study['panels'], strict=True):
        require(panel['name'] == label and all(type(panel[k]) in (float, int) and math.isfinite(panel[k])
                for k in ('start', 'end', 'unix_start', 'unix_end'))
                and previous['end'] <= panel['start'] < panel['end']
                and previous['unix_end'] <= panel['unix_start'] < panel['unix_end']
                and abs((panel['unix_end']-panel['unix_start']) - (panel['end']-panel['start'])) < .1,
                'Changed panel order or overlapping GPU clock')
        previous = panel
    if study['resumed']:
        return None
    stats = duplex_clock.verify(clock, files, runs, rounds=end)
    return dict(stats, panel_s={p['name']: p['end']-p['start'] for p in study['panels']},
                through_panels_s=previous['end']-clock['start'])


def schedule(raw, label, plan, spec):
    require(digest(raw) == plan.WORKLOADS[label], 'Changed training schedule')
    registrations = plan.REGISTRATIONS
    if spec.root == group_clock.CONTEXT:
        # Pin the physical lane before decoding its common deal stream.
        registrations = registrations[label]
        label = label.rsplit('-', 1)[0]+'-0'
    if spec.root == 'cloud-late-e834':
        from queue_late import CONTROLS
        job, lane = label.rsplit('-', 1)
        label = CONTROLS[job]+'-'+lane
    rounds = heads.workload(raw, label, spec, links='current')
    # Avoid a second 100 MB string plus its UTF-8 copy for long schedules.
    pairs = sha256(b'[')
    for i, row in enumerate(rounds):
        if i:
            pairs.update(b',')
        pairs.update(json.dumps(row['pairs'], separators=(',', ':')).encode())
    pairs.update(b']')
    require(pairs.hexdigest() == registrations, 'Changed registration order')
    return rounds


def device(attempt, job, sha, slot, pins, plan, spec, *, scripts=SCRIPTS, coverage=None, window_check=None,
           matched=False, detail=None, grouped=False):
    require(grouped is (spec.root in group_clock.ROOTS), 'Mismatched grouped evaluation protocol')
    name, args, cache = job['name'], job['args'], {}
    seeds = plan.SEEDS[name]
    require(('--window-curve' in args) == (window_check is not None), 'Mismatched terminal verifier')
    files, hashes = heads.read_archive(attempt/(name+'.tar.gz'), job, sha, cache_hashes=cache,
                                       extended=True, curve=True)
    omitted = None
    if window_check is not None:
        omitted = window_check(attempt/(name+'.tar.gz'), job, files, hashes)
    queue, study = (json.loads(files[k+'.json']) for k in ('queue', 'study'))
    require(name == tuple(plan.SEEDS)[slot] and queue['args'] == args[1:] and '4090' in queue['device']
            and all(pins[str(PurePosixPath(args[0]).with_name(k))] == v for k, v in scripts.items())
            and queue['worker'] == scripts['native.py'] and queue['trial'] == scripts['native_trial.py']
            and queue['parent'] == pins[args[args.index('--scratch')+1]]
            and queue['past'] == pins[args[args.index('--past')+1]]
            and queue['simulator'] == pins[spec.exe] == plan.SIM
            and set(study['performance']) == set(LANES) and len(cache) == len(FINAL),
            'Changed queue, learner, simulator or evaluation references')
    span = spec.root in SUSTAINED_ROOTS
    mid, end = (120, 240) if span else (16, 40)
    paths = panel_paths(mid, end)
    independent = span or spec.root in ('cloud-switch-e546', 'cloud-late-e834', group_clock.STREAM,
                                        group_clock.FRONTIER)
    warm = grouped or independent or spec.root == 'cloud-warm-e475' or spec.root in PEER_GROUPS
    if warm:
        require(matched is (not independent) and omitted is not None
                and args[args.index('--scratch')+1] == f'.neural/study/{name}/parent.pt'
                and queue['parent'] == hashes['scratch.pt'] == plan.PARENTS[name], 'Wrong warm input')
    pairing = spec.root == 'cloud-pairing-e494'
    context = spec.root == group_clock.CONTEXT
    shared_opening = False
    if pairing:
        import pairing_results
        require(matched and omitted is not None, 'Expected matched window evidence')
        schedules = pairing_results.schedules(files, name, plan, spec)
        # E494's identical first updates can serialize to identical bytes.
        shared_opening = pairing_results.shared_opening(files, omitted)
    runs, openings = {}, {}
    for i, seed in enumerate(seeds):
        lane, label = LANES[i], f'{name}-{0 if matched and not context else i}'
        rounds = schedules[i] if pairing else schedule(files[lane+'-workload.json'], label, plan, spec)
        runs[lane], first = verify_lane(files, hashes, queue, i, rounds, seed, study['performance'][lane],
                                        protocol=spec, seeds=plan.SEEDS, omitted=omitted, matched=matched)
        del rounds
        # E1047 exchanges Runner titles before the first action. Both tapes
        # must pass independent verification, but their actions may diverge.
        # Route uses matched openings but independent sampler and optimizer seeds.
        if (warm and not independent and not context and spec.root != group_clock.ROUTE) or spec.root in ('cloud-soft-e484', 'cloud-order-e521') or pairing:
            # Includes ordered TS checks and repair hashes, excludes both
            # optimization passes and all worker timestamps.
            if i == 0:
                before_update = first
            else:
                require(first == before_update, 'Unmatched opening credit, audit, actions or recovery')
        openings[lane] = {k: first[k] for k in ('rollout', 'actions', 'behavior')}
    commitments = set() if omitted is None else set(omitted.values())
    commitments.update(hashes[f'{a}/{i:04d}.pt'] for a in LANES for i in range(spec.rounds)
                       if omitted is None or f'{a}/{i:04d}.pt' not in omitted)
    # Staged compact parents are exact byte copies. E834 starts fresh AdamW.
    require(len(commitments | {queue['parent'], queue['past'], hashes['scratch.pt']})
            == len(LANES)*spec.rounds + (2 if warm else 3) - int(shared_opening),
            'Repeated checkpoint or frozen reference')
    totals = timing(study, files, runs, ages=(mid, end), grouped=grouped, early=spec.root in group_clock.EARLY_ROOTS)
    hits = {label: _hits(files, label, first='direct') for label in paths}
    panels = {label: checked_panel(files, cache, queue, label, args[1]+'/'+path, hashes[path], spec)
              for label, path in paths.items()}
    deals = panels['direct'][1]
    require(len(deals) == len({tuple(d.families) for d in deals}) == 144
            and all(len({d.families[i] for d in deals}) == 12 for i in (0, 1)), 'Incomplete family grid')
    fields = ('games', 'decisions', 'updates', 'epochs', 'segments', 'replayed', 'disputed', 'reused_credit_rounds')
    extra = {} if coverage is None else {'coverage': coverage(files, runs)}
    if spec.root == 'cloud-late-e834':
        extra['cache'] = cache
    if detail is not None:
        extra['detail'] = detail(files, panels)
    if omitted is not None:
        extra['window'] = dict(manifest=hashes['window.json'],
                               measured={p: hashes[p] for p in paths.values()}, omitted_commitments=omitted)
    return dict(slot=slot, job=name, seeds=seeds, archive=sha, resumed=study['resumed'], totals=totals,
                training={lane: {k: r[k] for k in fields} for lane, r in runs.items()}, openings=openings,
                initial=hashes['scratch.pt'], endpoints={k: hashes[paths[f'{k}-{end}']] for k in LANES},
                midpoints={k: hashes[paths[f'{k}-{mid}']] for k in LANES},
                controls=panels['direct'][0]['controls'], hits=hits,
                capped={k: sum(len(d.capped) for d in games) for k, (_, games) in panels.items()},
                rows=compare(panels, study['changes'], seeds, ages=(mid, end)), **extra)


def summarize(devices):
    a, b = devices
    require(a['initial'] == b['initial'] and len({s for d in devices for s in d['seeds']}) == 4
            and len({sha for d in devices for t in ('midpoints', 'endpoints') for sha in d[t].values()}) == 8
            and all(len({s[k] for d in devices for s in d['openings'].values()}) == 4
                    for k in ('rollout', 'actions', 'behavior'))
            and all(a['controls'][k] != b['controls'][k] for k in FINAL), 'Repeated stream or changed parent')
    return dict(devices=devices, pooled=None if any(d['resumed'] for d in devices) else pooled(devices),
                games_per_seed={'16': 6912, '40': 17280},
                note='pp is round 40 minus round 16. Intervals pair deals within each training seed. '
                     'Lanes on one GPU share the development grid. No across-seed interval. '
                     'Throughput excludes evaluation and transferred model setup. Restarted clocks are omitted.')


def report(attempt, controller=None, *, detail=None):
    import curve_plan as plan
    spec = protocol(plan)
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    return summarize([device(attempt, j, receipts[j['name']], i, pins, plan, spec, detail=detail)
                      for i, j in enumerate(jobs)])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
