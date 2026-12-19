"""Read only committed training prefixes of E173, E236, E243 and E280, even during evaluation.

From game/: python -B bench/neural/rate_progress.py .neural/cloud-rate-e173c/attempt-...
    --controller .neural/cloud-pointers-e164/after25.log

Trust the pinned worker and local backup receipts. Check transcripts against the
stored audit and PPO counts, without re-simulating, reading model internals, or
using uncommitted log tails. The last marker's worker clock includes startup
and accepted segments, excluding downtime, lost work, teardown and panels.
For D/E, Focus and Paired supply the attempt and its campaign.log. Use heads_replicates.py for
terminal Rate comparisons and bounded_replicates.py for Focus or Paired strength. Add --replay EXE --workers 4 to compare
a trusted local simulator against every accepted transcript in the receipts.
This requires the native training Python environment. No new TS audit is run.
"""
import argparse
import json
import math
from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as critic
import check_handoff
import heads_replicates as heads
from controller_log import launches
from dual_pair_report import checked_round
from dual_report import digest, require
from heads_replicates import RATE
from selfplay_cost import check_epochs, cost


def study(attempt):
    for protocol in critic.CREDIT_STUDIES:
        if attempt.parent.name == protocol.root:
            return protocol
    protocol = heads.STUDIES.get(attempt.parent.name)
    require(protocol in (RATE, heads.RATE_LONG), 'Expected a registered Rate, Focus or Paired study')
    return protocol


def receipts(controller, attempt):
    protocol = study(attempt)
    require(attempt.parent.name == protocol.root and re.fullmatch(r'attempt-[0-9a-f]{32}', attempt.name),
            'Expected a training attempt directory')
    pinned = active = found = False
    latest = {}
    for line in launches(controller):
        fields = line.split()
        if line.startswith('dual plan '):
            active = False
            pinned = fields == ['dual', 'plan', protocol.root, protocol.launch]
        elif line.startswith('attempt '):
            active = re.split(r'[/\\]', line[8:].strip())[-1] == attempt.name
            if active:
                require(pinned, 'Unexpected study launch')
                found = True
        elif active:
            for slot, job in re.findall(r'device (\d+) (\S+)', line):
                if job in protocol.seeds:
                    require(int(slot) == list(protocol.seeds).index(job), 'Wrong GPU assignment')
            if not fields or fields[0] not in protocol.seeds:
                continue
            name, *parts = fields
            terminal = parts[:1] == ['completed']
            if not terminal and parts[:2] != ['backed', 'up']:
                continue
            step, count, sha, _ = parts[1 if terminal else 2:]
            step, count = int(step), int(count)
            # A restored terminal object may announce zero *new* markers.
            if terminal and count == 0:
                count = 2 * protocol.rounds
            previous = latest.get(name, {})
            require(0 < count <= 2 * protocol.rounds and (not terminal or count == 2 * protocol.rounds)
                    and step > previous.get('step', 0) and count >= previous.get('count', 0)
                    and not previous.get('terminal') and re.fullmatch('[a-f0-9]{64}', sha),
                    'Inconsistent training receipt')
            latest[name] = dict(step=step, count=count, sha256=sha, terminal=terminal)
    require(found, 'Missing pinned attempt')
    return latest


def committed(hashes, count, *, protocol=RATE, order=None):
    if order is None:
        order = list(protocol.arms)
    require(sorted(order) == sorted(protocol.arms), 'Wrong training arms')
    keys = [f'{arm}/{i:04d}.ready.json' for arm in order for i in range(protocol.rounds)]
    require(0 < count <= len(keys) and {k for k in hashes if k.endswith('.ready.json')} == set(keys[:count]),
            'Noncontiguous or unreceipted training prefix')
    return {arm: min(protocol.rounds, count - j * protocol.rounds) for j, arm in enumerate(order)
            if j * protocol.rounds < count}


def worker(queue, hashes, arm, seed, *, protocol=RATE):
    root = queue['args'][0]
    settings = dict(checkpoint=root+'/scratch.pt', runtime='bun', exe=protocol.exe, captions=True,
                    forced_passes=True, stream_audit=True, repair_mismatches=True, audit_workers=12,
                    parallel=384, iterations=protocol.rounds, lr=protocol.arms[arm]['lr'], kl_penalty=.2, entropy=.003,
                    length=16, batch=1024, seed=seed, epochs=2, resident=True, device='cuda',
                    persistent_audit=True, overlap_credit=True, catalogue_padding=True, defer_hashes=True,
                    packed_rollout=True, run_history=True, bf16=True, cuda_graphs=True, compact_graphs=True)
    cmd = [root+'/workload.json', root+'/'+arm]
    for key, value in settings.items():
        cmd.append('--'+key.replace('_', '-'))
        if value is not True:
            cmd.append(str(value))
    identity = dict(args=cmd, worker=queue['worker'], torch=queue['torch'], experiment=hashes['experiment.json'],
                    initial=hashes['scratch.pt'], workload=hashes['workload.json'])
    settings.update(workload=cmd[0], output=cmd[1], checkpoint_sha256=identity['initial'],
                    workload_sha256=identity['workload'], profile=heads.PROFILE, width=64, depth=2, bucket=True,
                    belief_mode='none', reference=False, joint_recovery=False, pump_gae=False, live_ice=False,
                    subroutines=False, corp_text=False, transfer=False, split_cohorts=False, pipeline=False,
                    pinned_readback=False, pack_readout=False)
    return identity, settings


def prefix(files, hashes, queue, arm, seed, rounds, *, protocol=RATE):
    ordered = protocol.key in ('focus', 'paired', 'boost')
    recipe = critic.worker if ordered else worker
    identity, settings = recipe(queue, hashes, arm, seed, protocol=protocol)
    require(json.loads(files[arm+'/args.json']) == settings, arm + ' worker settings')
    rows, logs, segments = [], [], set()
    wall = 0.
    for i, spec in enumerate(rounds):
        key = f'{arm}/{i:04d}'
        marker = json.loads(files[key+'.ready.json'])
        expected = check_handoff._files(hashes, key)
        recovery = {k: hashes[key+k] for k in (*check_handoff.OPTIONAL, *check_handoff.REPAIRS) if key+k in hashes}
        expected.update({(f'{i:04d}' if k in check_handoff.REPAIRS else '')+k: v for k, v in recovery.items()})
        expected['args.json'] = hashes[arm+'/args.json']
        require(marker['identity'] == identity and marker['files'] == expected, key + ' commit mismatch')
        check_handoff._resume(marker, key, i, 'scratch')
        log = marker['log']
        update, = [r for r in log if 'iteration' in r]
        verified, = [r for r in log if 'verified' in r]
        epochs = [r['ppo'] for r in log if 'ppo' in r]
        t = log[-1]
        critic.check_boost_timer(t, arm, i, protocol)
        counts, proof = checked_round(files, key, spec, update, verified, epochs)
        extras = set()
        if counts['replayed'] > counts['disputed']:
            extras.update(('.provisional.json', '.retry.json'))
        if counts['disputed']:
            extras.update(('.disputed.json', '.disputes.json', '.referee.json'))
        require(recovery.keys() == extras, key + ' incomplete or stale recovery files')
        require(0 < t['total_s'] <= marker['wall_s'] - wall + 1e-6
                and critic.valid_credit(t, counts, protocol)
                and all(math.isfinite(verified[k]) and verified[k] >= 0 for k in ('audit_s', 'native_s', 'recovery_s'))
                and sum(verified[k] for k in ('native_s', 'audit_s', 'recovery_s')) <= t['rollout_s'] + 1e-6
                and all(math.isfinite(e[k]) for e in epochs for k in (
                    'behavior_kl', 'clip_fraction', 'entropy', 'policy_loss', 'value_mse', 'change_loss')),
                key + ' invalid worker metrics')
        raw = critic.raw_behavior(protocol, update, arm, epochs) if ordered else proof['behavior']
        if not i:
            match = critic.first_round(proof, update, raw, recovery, hashes[key+'.json'], protocol)
            opening = digest(json.dumps(match, sort_keys=True).encode())
        wall = marker['wall_s']
        segments.add(marker['segment'])
        logs.extend(log)
        rows.append(dict(iteration=i, wall_s=wall, **counts, policy_rows=epochs[0]['steps'], timing=t,
                         native_s=verified['native_s'], audit_s=verified['audit_s'], recovery_s=verified['recovery_s'],
                         reuse=t.get('reused_credit', False), epoch2=epochs[1], checkpoint=hashes[key+'.pt'],
                         actions=proof['actions'], rollout=proof['rollout'], behavior=proof['behavior']))
        if arm == 'focused':
            rows[-1].update(decision_critic=update['decision_critic'], baseline_behavior=raw)
        if protocol.key == 'paired':
            rows[-1]['paired_actor'] = update['paired_actor']
            if arm == 'joint':
                rows[-1]['baseline_behavior'] = raw
    updates, timers = check_epochs(logs, 2)
    stats = cost(dict(wall_s=wall, games=432*len(rows), decisions=sum(r['decisions'] for r in rows),
                      iterations_s=sum(t['total_s'] for t in timers)), updates, timers, 2)
    totals = {k: sum(r[k] for r in rows) for k in (
        'steps', 'policy_rows', 'replayed', 'disputed', 'native_s', 'audit_s', 'recovery_s', 'reuse')}
    if (protocol == critic.FOCUS and arm == 'focused' and queue['args'][0] == '.neural/focus-a'
            and len(rows) >= 12):
        totals['typescript_primary'] = critic.focus_recovery(files, 'focused/0011')
        rows[11]['typescript_primary_s'] = rows[11]['native_s']
        totals['rust_primary_s'] = totals['native_s'] - rows[11]['native_s']
        if len(rows) >= 14:
            totals['restart'] = critic.focus_finish(files)
    if protocol.key == 'paired':
        totals['by_seat'] = critic.paired_summary([r['paired_actor'] for r in rows])
    return dict(stats, **totals, lr=settings['lr'], segments=len(segments), opening=opening, rounds=rows)


def trial(path, job, pins, receipt, *, protocol=RATE, transcripts=None):
    name, argv = job['name'], job['args']
    longer = protocol == heads.RATE_LONG
    files, hashes = heads.read_archive(path, job, receipt['sha256'], extended=longer or protocol.key == 'boost')
    if longer:
        require(argv[-1] == '--rate-halves' and hashes['workload.json'] == heads.LONG_WORKLOADS[name],
                name + ' changed extended workload or scoring schedule')
        argv = argv[:-1]  # The launcher consumes this flag before the training process.
    if protocol in critic.CREDIT_STUDIES:
        queue, args, order = critic.training_inputs(job, pins, files, hashes, protocol)
        seed = args['training_seed']
        counts = committed(hashes, receipt['count'], protocol=protocol, order=order)
        rounds = heads.workload(files['workload.json'], name, protocol, links='current')
        ordered = json.dumps([r['pairs'] for r in rounds], separators=(',', ':')).encode()
        require(digest(ordered) == critic.registration_pin(protocol), 'Changed registration order')
    else:
        counts = committed(hashes, receipt['count'], protocol=protocol)
        queue, exp = (json.loads(files[k+'.json']) for k in ('queue', 'experiment'))
        frozen = {k: pins[argv[argv.index('--'+k)+1]] for k in ('scratch', 'past', 'exe')}
        args, seed = exp['arguments'], protocol.seeds[name]
        require(queue['args'] == argv[1:] and queue['trial'] == pins[argv[0]]
                and queue['worker'] == pins[argv[0].replace('native_trial.py', 'native.py')]
                and (queue['parent'], queue['past'], queue['simulator']) == tuple(frozen.values())
                and exp['frozen'] == frozen and exp['arm'] == 'v6-pass' and exp['rates'] == {'scratch': 3e-6}
                and exp['transferred'] == {'scratch': hashes['scratch.pt']} and exp['workload'] == hashes['workload.json']
                and len({queue['parent'], hashes['scratch.pt'], queue['past']}) == 3
                and args['training_seed'] == seed and args['seed'] == name and args['deals'] == name+'-dev'
                and args['rate'] == 'scratch' and args['iterations'] == protocol.rounds and args['threads'] == 6
                and args['workers'] == 12 and args['slots'] == 384 and not args['smoke'], name + ' provenance')
        rounds = heads.workload(files['workload.json'], name, protocol)
    arms = {k: prefix(files, hashes, queue, k, seed, rounds[:n], protocol=protocol) for k, n in counts.items()}
    require(len({v['opening'] for v in arms.values()}) == 1, name + ' unmatched first rollout')
    if transcripts is not None:
        # Only the validated in-memory bytes belong to this receipt. A new
        # snapshot can replace the local tar while other lanes are checked.
        for arm, count in counts.items():
            write_rounds(transcripts / name / arm, arm, count, files)
    return dict(receipt=receipt, initial=hashes['scratch.pt'], arms=arms,
                registrations=digest(json.dumps([r['pairs'] for r in rounds]).encode()))


def report(attempt, controller, *, transcripts=None):
    protocol = study(attempt)
    jobs, pins = heads.plan(attempt.parent, study=protocol)
    marks = receipts(controller, attempt)
    trials = {j['name']: trial(attempt/(j['name']+'.tar.gz'), j, pins, marks[j['name']], protocol=protocol,
                               transcripts=transcripts)
              for j in jobs if j['name'] in marks}
    require(len({(t['initial'], t['registrations']) for t in trials.values()}) <= 1,
            'Different parents or registrations')
    require(len({next(iter(t['arms'].values()))['opening'] for t in trials.values()}) == len(trials),
            'Unexpected duplicate opening across training seeds')
    return dict(attempt=attempt.name, trials=trials, awaiting=sorted(protocol.seeds.keys()-marks.keys()))


def write_rounds(folder, arm, count, files):
    folder.mkdir(parents=True)
    for i in range(count):
        for suffix in ('.json', '.choices.json', '.audit.json'):
            leaf = f'{i:04d}{suffix}'
            (folder / leaf).write_bytes(files[arm + '/' + leaf])


def simulate(item):
    from native_replay import replay
    path, exe = item
    result = replay(path, exe)
    result['workload'] = '/'.join(path.parts[-3:])
    return result


def with_replay(attempt, controller, exe, workers):
    from concurrent.futures import ProcessPoolExecutor
    exe = exe.resolve(strict=True)
    before = digest(exe.read_bytes())
    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        data = report(attempt, controller, transcripts=root)
        trials = data['trials']
        require(trials and not data['awaiting'], 'Wait for both receipts before replay')
        arms = [a for t in trials.values() for a in t['arms'].values()]
        jobs = [(root / name / arm / f'{i:04d}.json', exe)
                for name, t in trials.items() for arm, a in t['arms'].items() for i in range(a['updates'])]
        start = perf_counter()
        with ProcessPoolExecutor(max_workers=workers) as pool:
            results = list(pool.map(simulate, jobs))
        elapsed = perf_counter() - start
    require(before == digest(exe.read_bytes()), 'Local simulator changed during replay')
    totals = dict(games=0, complete=0, steps=0, rows=0, recovered=0, unsupported=0, mismatched=0, regressions=0)
    for row in results:
        for k in totals:
            totals[k] += len(row[k]) if isinstance(row[k], list) else row[k]
    require(totals['games'] == sum(a['games'] for a in arms), 'Missing games')
    if totals['games'] == totals['complete']:
        for field, expected in [('steps', 'steps'), ('rows', 'policy_rows'), ('recovered', 'replayed')]:
            require(totals[field] == sum(a[expected] for a in arms), 'Replay count mismatch for ' + field)
    data['replay'] = dict(exe_sha256=before, wall_s=elapsed, workers=workers, rounds=results, **totals)
    return data


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path, required=True)
    parser.add_argument('--replay', type=Path, metavar='EXE')
    parser.add_argument('--workers', type=int, default=1)
    opts = parser.parse_args()
    if opts.workers < 1 or (not opts.replay and opts.workers != 1):
        parser.error('Expected a positive worker count with --replay')
    result = (with_replay(opts.attempt, opts.controller, opts.replay, opts.workers)
              if opts.replay else report(opts.attempt, opts.controller))
    print(json.dumps(result, allow_nan=False, indent=2))
    if opts.replay and result['replay']['games'] != result['replay']['complete']:
        sys.exit(1)
