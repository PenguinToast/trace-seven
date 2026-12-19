"""E392 and E423 terminal training evidence. Read only authenticated logs and hashes.

The caller validates the queue, transfer, registration schedule and archive.
The worker checks equality of opening model and optimizer tensors. Their
serialized files differ by treatment metadata, so this reader compares the
opening trajectories, learner inputs, epochs and RNG without loading weights.
"""
from dataclasses import replace
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
import check_handoff
from dual_report import require
from duplex_evidence import _recovery
from lagged_proof import verify_rotation
from native_audit import _can_replace
import queue_lagged


def rotation_arms(key):
    require(key in ('rotation', 'corp-lag'), 'Unknown rotation protocol')
    flags = dict(corp_rival_only=True) if key == 'corp-lag' else {}
    return {arm: dict(rival_lag=lag, **flags) for arm, lag in (('control', 0), ('older', 8))}


def _same(left, right):
    # JSON bool and integer settings must not alias through Python equality.
    return json.dumps(left, sort_keys=True, allow_nan=False) == json.dumps(right, sort_keys=True, allow_nan=False)


def _worker(queue, hashes, arm, seed, protocol):
    # E367's ordinary GPU command with no speculative credit. The rival
    # argument follows --ppo-no-prefill; no training settings are inferred.
    identity, saved = bounded.worker(queue, hashes, arm, seed, protocol=replace(protocol, key='horizon'))
    identity['args'].remove('--overlap-credit')
    del saved['overlap_credit']
    return identity, saved


def _verify(files, hashes, key, i, spec, marker, identity, evidence):
    log = marker['log']
    require(len(log) == 6, key+' missing CUDA graph record')
    check_handoff._resume(marker, key, i, 'scratch')
    audit, update = log[0], log[2]
    counts, proof, rows = bounded.checked_rollout(files, key, spec, update, audit)
    require(all(_can_replace(j, outcome) and 'mismatch' not in outcome
                for j, outcome in enumerate(proof['checked']))
            and evidence['rows'] + evidence['all_decisions'] - evidence['decisions'] <= rows,
            key+' invalid audit or too many learner rows')
    counts.update(rows=evidence['rows'], all_rows=rows, all_decisions=evidence['all_decisions'])
    extra = set()
    if counts['replayed'] > counts['disputed']:
        extra.update(('.retry.json', '.provisional.json'))
    if counts['disputed']:
        extra.update(('.referee.json', '.disputed.json', '.disputes.json'))
    require(extra == {k for k in (*check_handoff.OPTIONAL, *check_handoff.REPAIRS) if key+k in hashes},
            key+' stale or missing repair artifacts')
    _recovery(files, key, spec, audit)
    expected = check_handoff._files(hashes, key)
    expected['args.json'] = hashes[key.split('/')[0]+'/args.json']
    expected.update({(f'{i:04d}' if k in check_handoff.REPAIRS else '')+k: hashes[key+k] for k in extra})
    require(marker['identity'] == identity and marker['files'] == expected, key+' changed commit')
    if i == 0:
        proof.update(schedule=hashes[key+'.json'], recovery={k: hashes[key+k] for k in extra},
                     epochs=log[-3:-1], rng=[marker[k] for k in ('cpu', 'cuda', 'shuffle')],
                     seats=update['rotation']['seats'], opening=evidence)
    return counts, proof


def _arm(files, hashes, queue, arm, perf, specs, seed, protocol, seen, verify):
    identity, saved = _worker(queue, hashes, arm, seed, protocol)
    require(_same(json.loads(files[arm+'/args.json']), saved), arm+' changed worker arguments')
    names = [f'{arm}/{i:04d}' for i in range(len(specs))]
    required = {arm+'/args.json'} | {k+ext for k in names for ext in (*check_handoff.REQUIRED, '.ready.json')}
    optional = {k+ext for k in names for ext in (*check_handoff.OPTIONAL, *check_handoff.REPAIRS)}
    require(required <= {k for k in hashes if k.startswith(arm+'/')} <= required | optional,
            arm+' missing or stale training artifacts')
    wall, clocks, prior, segments = 0., {}, [], []
    logs, counts, second = [], [], []
    excluded = dict(rival_decisions=0, current_excluded_decisions=0) if protocol.key == 'corp-lag' else {}
    for i, (key, spec) in enumerate(zip(names, specs, strict=True)):
        marker = json.loads(files[key+'.ready.json'])
        log = marker['log']
        evidence = verify(arm, i, seed, spec['games'], identity['initial'], prior, log)
        for k in excluded:
            excluded[k] += evidence[k]
        count, proof = _verify(files, hashes, key, i, spec, marker, identity, evidence)
        if i == 0:
            opening = proof
        sha = hashes[key+'.pt']
        require(sha not in seen, key+' reused checkpoint')
        seen.add(sha)
        prior.append(sha)
        segment, end = marker['segment'], marker['wall_s']
        require(all(type(t) in (int, float) and math.isfinite(t) and t > 0 for t in (segment, end))
                and end > wall and log[-1]['total_s'] <= end-wall+1e-5, key+' invalid training wall clock')
        if not segments or segment != segments[-1]:
            require(segment not in segments, key+' noncontiguous restored segment')
            segments.append(segment)
        wall = end
        if i+1 in (16, 32):
            clocks[i+1] = wall
        logs.extend(log)
        counts.append(count)
        second.append(dict(iteration=i, **{k: log[-2]['ppo'][k] for k in
                                          ('choices', 'behavior_kl', 'clip_fraction', 'entropy')}))

    recorded = [json.loads(line) for line in files[arm+'.log'].splitlines()]
    require(_same(logs, [r for r in recorded if set(r) != {'arena'}]), arm+' changed worker log')
    updates, timers = bounded.check_epochs(logs, 2)
    stats = bounded.cost(perf, updates, timers, 2)
    totals = {k: sum(c[k] for c in counts) for k in counts[0]}
    peak = max(t['peak_MiB'] for t in timers)
    audit = {k: sum(r[k] for r in logs if 'verified' in r) for k in ('native_s', 'recovery_s', 'audit_s')}
    require(perf['wall_s'] == wall and perf['timing_segments'] == len(segments)
            and perf['epoch2'] == second and perf['peak_MiB'] == peak
            and all(perf[k] == n for k, n in totals.items() if k != 'all_rows')
            and bounded.same_time(perf['games_s'], stats['games_per_hour']/3600)
            and bounded.same_time(perf['decisions_s'], stats['decisions_per_second'])
            and all(bounded.same_time(perf[k], t) for k, t in audit.items()), arm+' inconsistent summary')
    stats.update(totals, segments=len(segments), peak_MiB=peak, epoch2=second, **audit, **excluded)
    return stats, clocks, opening


def training(files, hashes, queue, study, order, specs, seed, protocol):
    """Check both arms against their own histories and a common opening."""
    name = Path(queue['args'][0]).name
    source, verify = queue_lagged, verify_rotation
    if protocol.key == 'corp-lag':
        import queue_corp_lag as source
        from corp_lag_proof import verify_rotation as verify
        require({k for k in hashes if k.endswith('.ready.json')} ==
                {f'{arm}/{i:04d}.ready.json' for arm in ('control', 'older') for i in range(32)},
                'Unexpected Corp-only commit set')
    require(len(specs) == protocol.rounds == 32 and queue['worker'] == source.WORKER
            and _same(protocol.arms, rotation_arms(protocol.key))
            and source.PAIRS.get(name) == (seed, tuple(order)) and protocol.seeds[name] == seed
            and queue['args'][:3] == ['.neural/'+name, '--'+protocol.key+'-order', order[0]+'-first']
            and tuple(study['performance']) == tuple(order) and type(study['resumed']) is bool
            and all(s['games'] == 432 and s['seed'] == f'{name}/{i}/0' for i, s in enumerate(specs)),
            'Changed rotation protocol, arm order or restart status')
    seen = {hashes['scratch.pt'], queue['past'], queue['parent']}
    runs, clocks, proof = {}, {}, {}
    for arm in order:
        runs[arm], clocks[arm], proof[arm] = _arm(files, hashes, queue, arm, study['performance'][arm],
                                                 specs, seed, protocol, seen, verify)
        require(study['resumed'] or runs[arm]['segments'] == 1, arm+' hidden restart')
    first = proof['control']
    require(_same(first, proof['older']) and _same(first['opening'], study['opening']),
            'Changed matched opening or published learner evidence')
    return runs, clocks, dict(rollout=first['rollout'], actions=first['actions'], behavior=first['behavior'],
                              decisions=first['opening']['decisions'],
                              all_behavior=first['opening']['all_behavior_sha256'])
