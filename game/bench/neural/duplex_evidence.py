"""Read one E348 child from an authenticated archive without loading weights.

The caller pins the queue, ordered registration schedules, worker and initial
transfer. Child clocks include waits for the peer. Use the coordinator clock
for joint throughput, never a sum of concurrent child times or rates.
"""
from dataclasses import replace
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
from dual_pair_report import GAMES, same_time
from dual_report import digest, require
import group_clock
from native_audit import POLICY_LIMIT, _can_replace
from queue_duplex import SEEDS


PROTOCOL = replace(bounded.SAMPLE, rounds=4, arms={'lane0': {}, 'lane1': {}})


def _recovery(files, key, spec, verified):
    """Check both intermediate tapes in order. Replaced deals run from their opening."""
    replayed, disputed = verified['replayed'], verified['disputed']
    require(all(type(i) is int and 0 <= i < GAMES for i in replayed + disputed)
            and sorted(set(replayed)) == replayed and sorted(set(disputed)) == disputed
            and set(disputed) <= set(replayed), key+' recovery order')
    if not replayed:
        return
    retired = sorted(set(replayed) - set(disputed))
    for tag, ids in (('retry', retired), ('referee', disputed)):
        if ids:
            subset = dict(spec, games=len(ids), parallel=min(spec['parallel'], len(ids)),
                          ordinals=ids, pairs=[spec['pairs'][i] for i in ids])
            actual = json.loads(files[f'{key}.{tag}.json'])
            require(json.dumps(actual) == json.dumps(subset), key+' changed recovery workload')
    after = json.loads(files[key+'.choices.json'])
    for tag, ids in (('disputed', disputed), ('provisional', retired)):
        if not ids:
            continue
        before = json.loads(files[f'{key}.{tag}.json'])
        require(isinstance(before, list) and len(before) == GAMES
                and all(before[i] == after[i] for i in range(GAMES) if i not in ids)
                and all(isinstance(trace, list) and len(trace) <= POLICY_LIMIT
                        and all(type(a) is int and a >= 0 for a in trace) for trace in before),
                key+' changed unrelated deal or malformed recovery tape')
        if tag == 'disputed':
            details = json.loads(files[key+'.disputes.json'])
            require(set(details) == set(map(str, ids)), key+' wrong disputed games')
            for i in ids:
                d = details[str(i)]
                native, ref = d['native'], d['referee']
                original = dict(deal=i, steps=native['steps'], passes=native['forced_passes'],
                                winner=native['winner'], digest=d['digest'])
                require(native['i'] == i and _can_replace(i, original) and _can_replace(i, ref)
                        and original != ref and len(before[i]) == original['steps'] - original['passes'],
                        key+' missing original discrepancy')
        after = before


def verify_lane(files, hashes, queue, slot, rounds, seed, perf, *, protocol=PROTOCOL, seeds=SEEDS, omitted=None,
                matched=False):
    """Validate original updates against one lane's own schedule and receipts.

    Pass the normalized rounds from heads_replicates.workload(..., links='current').
    The return contract is bounded_replicates.training, including first-round proof.
    """
    job = Path(queue['args'][0]).name
    require(job in seeds and type(slot) is int and slot in (0, 1)
            and type(seed) is int and seed == seeds[job][slot]
            and len(rounds) == protocol.rounds, 'Invalid duplex child')
    workloads = {f'{job}-{j}': hashes[f'lane{j}-workload.json'] for j in range(2)}
    expected = dict(parent=queue['parent'], initial=hashes['scratch.pt'], workloads=workloads,
                    seeds=list(seeds[job]), profile='v9-pass', teacher_free=True, simultaneous=True)
    span = protocol.root in bounded.SUSTAINED_ROOTS
    if protocol.root in (group_clock.STREAM, group_clock.FRONTIER):
        if protocol.root == group_clock.FRONTIER:
            from queue_frontier import PARENTS, SEEDS, WORKLOADS
        else:
            from queue_stream import PARENTS, SEEDS, WORKLOADS
        require(not matched and seeds == protocol.seeds == SEEDS and job in PARENTS
                and len(set(seeds[job])) == 2 and workloads.items() <= WORKLOADS.items()
                and expected['initial'] == expected['parent'] == PARENTS[job],
                'Wrong stream parent, seed or workload')
    elif protocol.root in (group_clock.FORECAST, group_clock.TEMPO, group_clock.ANCHOR, group_clock.CONTEXT):
        if protocol.root == group_clock.CONTEXT:
            from context_schedule import SEEDS, WORKLOADS
        elif protocol.root == group_clock.ANCHOR:
            from queue_anchor import SEEDS, WORKLOADS
        elif protocol.root == group_clock.TEMPO:
            from queue_tempo import SEEDS, WORKLOADS
        else:
            from queue_forecast import SEEDS, WORKLOADS
        require(matched and seeds == protocol.seeds == SEEDS and workloads.items() <= WORKLOADS.items()
                and expected['initial'] == expected['parent'] == protocol.course.parents[job]['checkpoint'],
                'Wrong matched pilot parent, seed or workload')
    elif protocol.root in group_clock.ROOTS:
        if protocol.root == group_clock.INTERACTION:
            from queue_interaction import PARENTS, SEEDS
        elif protocol.root == group_clock.MENU_COST:
            from queue_menu_cost import PARENTS, SEEDS
        elif protocol.root == group_clock.BALANCE:
            from queue_balance import PARENTS, SEEDS
        elif protocol.root == group_clock.MECHANICS:
            from queue_mechanics import PARENTS, SEEDS
        elif protocol.root in group_clock.SHARED_ROOTS:
            from queue_shared import PARENTS, SEEDS
        elif protocol.root == group_clock.TILING:
            from queue_tiling import PARENTS, SEEDS
        elif protocol.root == group_clock.BASELINE:
            from queue_baseline import PARENTS, SEEDS
        elif protocol.root == group_clock.PHASE:
            from queue_phase import PARENTS, SEEDS
        else:
            from queue_group import PARENTS, SEEDS
        require(matched and seeds == SEEDS and job in PARENTS
                and expected['initial'] == expected['parent'] == PARENTS[job],
                'Changed matched parent or seed')
    elif protocol.root == 'cloud-late-e834':
        from queue_late import CONTROLS, PARENTS, SEEDS
        require(not matched and seeds == protocol.seeds == SEEDS and job in PARENTS
                and expected['initial'] == expected['parent'] == PARENTS[job],
                'Wrong late conversion or seed')
    elif protocol.root == 'cloud-switch-e546':
        from queue_switch import PARENTS, SEEDS
        require(not matched and seeds == SEEDS and job in PARENTS and len(set(seeds[job])) == 2
                and expected['initial'] == expected['parent'] == PARENTS[job],
                'Wrong switch continuation or seed')
    elif span:
        rate = bounded.sustained_rate(protocol.root)
        require(not matched and seeds == protocol.seeds == rate.SEEDS and job in rate.PARENTS
                and len(set(seeds[job])) == 2
                and expected['initial'] == expected['parent'] == rate.PARENTS[job]['checkpoint'],
                'Wrong span parent or independent lane')
    elif protocol.root in bounded.PEER_GROUPS:
        from peer_league import NAMES, PARENT, SEEDS as PEER_SEEDS
        require(matched and job in NAMES and job[-1] in bounded.PEER_GROUPS[protocol.root]
                and seed == PEER_SEEDS[NAMES.index(job)] and expected['initial'] == expected['parent'] == PARENT,
                'Wrong peer job or warm parent')
    elif protocol.root == 'cloud-warm-e475':
        import warm_rate
        require(matched and seed in warm_rate.PARENTS
                and expected['initial'] == expected['parent'] == warm_rate.PARENTS[seed]['checkpoint'],
                'Wrong warm parent checkpoint')
    else:
        require(expected['initial'] != expected['parent'], 'Missing duplex transfer')
    # E494 and E1047 match chance and optimizer seeds across distinct deck schedules.
    pairing = protocol.root in ('cloud-pairing-e494', group_clock.CONTEXT)
    require(type(matched) is bool and (not pairing or matched)
            and len(set(workloads.values())) == (1 if matched and not pairing else 2)
            and (not matched or seeds[job][0] == seeds[job][1])
            and digest(files['experiment.json']) == hashes['experiment.json']
            and json.dumps(json.loads(files['experiment.json']), sort_keys=True) == json.dumps(expected, sort_keys=True),
            'Changed duplex experiment')
    arm = f'lane{slot}'
    workload = arm+'-workload.json'
    raw = files[workload]
    name = f'{job}-{0 if matched else slot}'
    if protocol.root == 'cloud-late-e834':
        name = f'{CONTROLS[job]}-{slot}'
    require(digest(raw) == hashes[workload]
            and all(json.dumps(a) == json.dumps(b) for a, b in zip(
                bounded.heads.workload(raw, name, protocol, links='current', strict=True), rounds, strict=True)),
            arm+' wrong training workload')
    keys = [f'{arm}/{i:04d}' for i in range(protocol.rounds)]
    retired = set() if omitted is None else set(omitted)
    if omitted is not None:
        count, mid = (240, 120) if span else (40, 16)
        require(queue['args'][1:3] == ['--window-curve', str(count)] and protocol.rounds == count
                and retired == {f'lane{j}/{i:04d}.pt' for j in (0, 1) for i in range(count)
                                if i not in (mid-1, count-1)},
                'Unexpected retired checkpoint set')
    for suffix in ('.ready.json', '.pt'):
        require({k for k in hashes if k.startswith(arm+'/') and k.endswith(suffix)}
                == {k+suffix for k in keys} - retired, arm+' incomplete or stale training artifacts')
    measured = [hashes[k+'.pt'] for k in keys if k+'.pt' not in retired]
    require(len(set(measured) | {hashes['scratch.pt']}) == len(measured)+1,
            arm+' repeated checkpoint')
    wall = 0.
    segments = []
    for key, spec in zip(keys, rounds, strict=True):
        marker = json.loads(files[key+'.ready.json'])
        log = marker['log']
        verify, = (r for r in log if 'verified' in r)
        update, = (r for r in log if 'iteration' in r)
        first, last = (r['ppo'] for r in log if 'ppo' in r)
        timer = log[-1]
        events = [r.keys() & {'iteration', 'ppo', 'total_s', 'verified'} for r in log]
        require([e for e in events if e] == [{'verified'}, {'iteration'}, {'ppo'}, {'ppo'}, {'total_s'}],
                key+' out-of-order update')
        require(all(type(x) in (float, int) and math.isfinite(x) and x >= 0
                    for x in (marker['segment'], marker['wall_s'], timer['total_s'],
                              verify['native_s'], verify['recovery_s'], verify['audit_s']))
                and 0 < timer['total_s'] <= marker['wall_s']-wall+.00001
                and 0 < timer['rollout_s'] <= timer['total_s']
                and sum(verify[k] for k in ('native_s', 'recovery_s', 'audit_s')) <= timer['rollout_s']
                and same_time(update['decisions_per_second'], update['decisions']/timer['rollout_s'])
                and same_time(timer['games_s'], GAMES/timer['total_s'])
                and same_time(timer['decisions_s'], update['decisions']/timer['total_s']),
                key+' inconsistent child clock')
        wall = marker['wall_s']
        # A resumed host can have a different monotonic clock origin.
        if not segments or segments[-1] != marker['segment']:
            require(marker['segment'] not in segments, key+' noncontiguous restored prefix')
            segments.append(marker['segment'])
        for epoch in (first, last):
            require(type(epoch['steps']) is int and type(epoch['choices']) is int
                    and 0 <= epoch['clip_fraction'] <= 1 and epoch['behavior_kl'] >= 0
                    and min(epoch[k] for k in ('entropy', 'change_loss', 'value_mse')) >= 0,
                    key+' invalid full PPO pass')
        _recovery(files, key, spec, verify)
    require(perf['wall_s'] == wall and 'epoch2' in perf, arm+' wrong endpoint clock or missing second pass')
    return bounded.training(files, hashes, queue, arm, perf, rounds, seed,
                            protocol=protocol, workload=workload, omitted=omitted)
