"""E470 independent readback of two devices, four modes, two learners per mode.

From game/ run python -IB bench/neural/integrated_results.py ATTEMPT.
Only accepted updates count. Never read a returned checkpoint as Python code.
"""
import argparse
import json
import math
from pathlib import Path
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_clock
import index_replicates as index
import integrated_evidence as evidence
import integrated_plan as plan
import ordered_actor
import ordered_submit
import queue_integrated as trial
from queue_integrated import require


ORIGINAL = 'b3c323bd31cc6cb661c5c0663cf5d1f2841b819bb9023c5a9ec02d2ef9f5d02b'
HASHES = ('initial', 'workload', 'input', 'actions', 'checked', 'rollout', 'behavior', 'rng', 'tensors')
COUNTS = ('games', 'decisions', 'steps', 'forced_passes', 'corp_wins')


def references():
    """Bind all sixteen E428 tensor digests to the first four committed updates."""
    result = {}
    for slot in range(2):
        name = 'ppo-428-'+'ab'[slot]
        path, = plan.SOURCE.glob('attempt-*/'+name+'.tar.gz')
        need = {f'.neural/{name}/lane{lane}/{i:04d}.pt': (lane, i) for lane in range(2) for i in range(4)}
        with tarfile.open(path, 'r|gz') as archive:
            for member in archive:
                if member.name not in need:
                    continue
                lane, i = need.pop(member.name)
                require(member.isfile() and 0 < member.size < 50_000_000, 'invalid archived model')
                raw = archive.extractfile(member).read()
                require(trial.digest(raw) == plan.tape(slot, lane, i)[1]['files']['.pt'], 'changed E428 store')
                result[f'{slot}{lane}{i}'] = evidence._tensors(raw, gpu=True)
                if not need:
                    break
            require(not need, 'missing E428 comparison')
    require(trial.digest(json.dumps(result, sort_keys=True).encode()) == ORIGINAL, 'E428 storage drift')
    return result


def reference(slot, lane, i, tensors):
    _, marker = plan.tape(slot, lane, i)
    tag = 'ab'[slot]+str(lane)+f'-{i:04d}'
    audit = plan.read(plan.ARCHIVE/(tag+'.audit.json'))
    files = marker['files']
    require(trial.digest(audit) == files['.audit.json'], 'changed TS receipt')
    row = marker['log'][-4]
    ppo = [entry['ppo'] for entry in marker['log'][-3:-1]]
    return dict(input=files['.json'], actions=files['.choices.json'],
                checked=evidence._digest(json.loads(audit)['checked']), initial=trial.PARENT,
                workload=trial.SCHEDULE[slot][lane], rollout=row['rollout_sha256'],
                behavior=row['behavior_sha256'], ppo=ppo, tensors=tensors[f'{slot}{lane}{i}'],
                rng=evidence._digest([marker[k] for k in ('shuffle', 'cpu', 'cuda')]),
                steps=ppo[0]['steps'], **{k: row[k] for k in COUNTS if k!='steps'})


def positive(x):
    return type(x) in (float, int) and math.isfinite(x) and x > 0


def update(row, i, mode, settings, cpu):
    m, t, routes = row['match'], row['timing'], row['routes']
    require(row['iteration'] == i and set(m) == {*COUNTS, *HASHES, 'ppo'}
            and all(index.sha256(sha) for sha in (row['checkpoint_sha256'], row['receipt_sha256'],
                                                 *(m[k] for k in HASHES)))
            and all(type(m[k]) is int and m[k] >= 0 for k in COUNTS)
            and m['games'] == (2 if cpu else 432) and m['corp_wins'] <= m['games']
            and m['initial'] == trial.PARENT and m['workload'] == settings['workload']
            and m['input'] == settings['inputs'][i] and m['steps'] >= m['decisions'] > 0
            and t['effective_lr'] == 3e-6 and len(m['ppo']) == 2, 'changed schedule or update')
    for p in m['ppo']:
        require(p['steps'] == m['steps'] and p['choices'] == m['decisions']
                and all(math.isfinite(p[k]) for k in ('policy_loss', 'value_mse', 'entropy',
                        'change_loss', 'behavior_kl', 'clip_fraction')), 'missing PPO metrics')
    repairs, disputes = routes['replayed'], routes['disputed']
    require(repairs == sorted(set(repairs)) and disputes == sorted(set(disputes))
            and set(disputes) <= set(repairs) and all(type(k) is int and 0 <= k < m['games'] for k in repairs),
            'invalid repair IDs')
    graph = routes['graphs']
    require((graph is None) == cpu and all(type(t[k]) in (float, int) and math.isfinite(t[k]) and t[k] >= 0
            for k in ('recovery_s', 'native_s', 'audit_s', 'credit_s', 'rollout_s', 'save_s', 'staging_s'))
            and t['native_s'] + t['recovery_s'] + t['audit_s'] <= t['rollout_s']+.001
            and len(t['epochs_s']) == 2 and all(positive(v) for v in t['epochs_s'])
            and positive(t['total_s']) and positive(t['wall_s']), 'invalid timing')
    audit = dict(verified=m['games'], streamed=True, replayed=repairs)
    rollout = dict(iteration=i, games=m['games'], decisions=m['decisions'], teacher_free=True)
    timer = dict(t, **{k: routes[k] for k in ('ordered_ppo', 'ordered_submit', 'ordered_actor')})
    log = [audit, *([] if cpu else [graph]), rollout, *(dict(ppo=p) for p in m['ppo']), timer]
    ordered_submit.verify(log, mode in ('submit', 'both'))
    proof = ordered_actor.verify(log, mode in ('actor', 'both'))
    if not cpu:
        require(graph['oom'] == 0 and 0 < t['peak_MiB'] < 24*1024, 'missing CUDA telemetry')
    return dict(segment=t['segment'], wall_s=t['wall_s'], log=log), proof


def expected(slot, lane, cpu):
    data = trial.workload(plan.schedule(slot, lane), slot, lane, cpu)
    return dict(workload=trial.digest(data), inputs=[trial.digest(json.dumps(dict(
        r, forced_passes=True, live_ice=True, subroutines=True, captions=True,
        access_links=True, current_links=True, run_history=True, mode='policy', warmup=0)).encode())
        for r in json.loads(data)['rounds']])


def phase(slot, raw, mode, settings, cpu):
    clock, lanes = raw['clock'], raw['lanes']
    rounds = 2 if cpu else 4
    require(raw['slot'] == slot and raw['mode'] == mode and len(lanes) == 2
            and clock['mode'] == 'overlap' and positive(clock['seconds'])
            and clock['unix_start'] < clock['unix_end'], 'wrong paired mode')
    files, runs, matches = {}, {}, []
    replays = disputes = selected = ordered = peak = 0
    ppo_s = guard_s = 0.
    for j, lane in enumerate(lanes):
        require(lane['slot'] == j and lane['mode'] == mode and len(lane['updates']) == rounds, 'wrong lane')
        prefix = 'lane'+str(j)
        decisions = games = 0
        previous = [0, 0, 0]
        for i, row in enumerate(lane['updates']):
            marker, proof = update(row, i, mode, settings[j], cpu)
            require(marker['segment'] == clock['start'], 'restarted phase')
            files[f'{prefix}/{i:04d}.ready.json'] = json.dumps(marker, allow_nan=False)
            if proof is not None:
                require(proof['before'] == previous, 'graph counter discontinuity')
                previous = [a+b for a, b in zip(previous, proof['frames'], strict=True)]
                selected += sum(proof['frames'])
                ordered += proof['ordered'][1]
                guard_s += proof['guard_s']
            matches.append(row['match'])
            games += row['match']['games']
            decisions += row['match']['decisions']
            ppo_s += sum(row['timing']['epochs_s'])
            peak = max(peak, row['timing']['peak_MiB'])
            replays += len(row['routes']['replayed'])
            disputes += len(row['routes']['disputed'])
        runs[prefix] = dict(segments=1, updates=rounds, epochs=2, games=games, decisions=decisions,
                            wall_s=marker['wall_s'])
    if cpu:
        metrics = dict(games=sum(r['games'] for r in runs.values()))
    else:
        metrics = duplex_clock.verify(clock, files, runs)
        require((ordered > 0) == (mode in ('actor', 'both')), 'ordered routing inactive')
    return matches, dict(metrics, decisions=sum(r['decisions'] for r in runs.values()), ppo_s=ppo_s,
                         repairs=replays, disputes=disputes, guard_s=guard_s, actor_frames=selected,
                         ordered_decisions=ordered, peak_MiB=peak)

def differences(source, target):
    require(len(source) == len(target) > 0, 'unmatched trajectories')
    return [dict(update=j % (len(source)//2), lane=j // (len(source)//2), fields=sorted(
            k for k in set(a) | set(b) if k not in a or k not in b or a[k] != b[k]))
            for j, (a, b) in enumerate(zip(source, target, strict=True)) if a != b]


def verify(slot, records, cpu=False, tensors=None):
    order = trial.order(slot, cpu)
    require(len(records) == len(order), 'incomplete arms')
    settings = [expected(slot, lane, cpu) for lane in range(2)]
    matches, metrics, end = {}, {}, 0.
    for mode, raw in zip(order, records, strict=True):
        require(raw['clock']['unix_start'] >= end, 'overlapping arms')
        matches[mode], metrics[mode] = phase(slot, raw, mode, settings, cpu)
        end = raw['clock']['unix_end']
    drift = {k: differences(matches['stock'], matches[k]) for k in order if k != 'stock'}
    stock = None if cpu else differences(
        [reference(slot, lane, i, tensors) for lane in range(2) for i in range(4)], matches['stock'])
    return dict(slot=slot, order=order, metrics=metrics, drift=drift, stock_vs_e428=stock,
                start=records[0]['clock']['unix_start'], end=end)


def summarize(devices):
    require([d['slot'] for d in devices] == [0, 1], 'expected both devices')
    concurrent = min(d['end'] for d in devices) - max(d['start'] for d in devices)
    require(concurrent > 0, 'no concurrent training')
    comparisons = {}
    for mode in trial.MODES[1:]:
        eligible = all(not d['drift'][mode] for d in devices)
        stock, treatment = ([d['metrics'][k]['seconds'] for d in devices] for k in ('stock', mode))
        comparisons[mode] = dict(exact_both=eligible, speedup=sum(stock)/sum(treatment) if eligible else None,
            device_speedups=[a/b for a, b in zip(stock, treatment, strict=True)] if eligible else None)
    return dict(devices=devices, comparisons=comparisons, concurrent_span_s=concurrent,
                note='Per-device wall includes launch, two collectors alternating with two learners, '
                     'independent TS checks, recovery, two PPO passes and saves. No strength panel. '
                     'Compare each mode with contemporaneous stock. E428 replay drift is separate. '
                     'Concurrent span includes between-arm receipt checks. Development only.')


def report(attempt):
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'wrong integrated experiment')
    pins = plan.build(check=True)
    names = [j['name'] for j in plan.jobs()[0]]
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], names)
    tensors = references()
    devices = []
    for slot, name in enumerate(names):
        data = index.records(attempt, name, receipts[name])
        devices.append(dict(name=name, archive=receipts[name], **verify(slot, data, tensors=tensors)))
    return dict(pins=pins, **summarize(devices))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('attempt', type=Path)
    print(json.dumps(report(p.parse_args().attempt), allow_nan=False, indent=2))
