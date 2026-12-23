"""E851. Verify published progress or both training-only terminal archives.

Use --progress to read a prefix. Terminal reports count each accepted game
once, check repairs, the original TS receipts and both passes, and expose
the four pairs of retained checkpoints for separate offline evaluation.
No weights are loaded and no games are simulated here.
"""
import argparse
from copy import deepcopy
import os
from dataclasses import replace
import json
from math import isfinite
from pathlib import Path, PurePosixPath
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_plan as plan
from circuit_rule import LANES, MID, ROUNDS, SEEDS, WORKLOADS, digest, require
import circuit_window as window
import duplex_clock
import heads_replicates as heads
from horizon_spec import HORIZON
import panel_pair_proof as proof
import published_window
import queue_circuit as worker
from span_window import _bind
from stream_curve_results import prefix_totals


def protocol():
    require(plan.TARGET.name == 'cloud-circuit-e851' and (ROUNDS, MID) == (240, 120)
            and tuple(SEEDS) == worker.CROSSOVER.jobs == window.NAMES
            and len({s for pair in SEEDS.values() for s in pair}) == len(set(WORKLOADS.values())) == 4,
            'Changed sustained study')
    return replace(HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=ROUNDS,
                   arms={lane: {} for lane in LANES}, seeds=SEEDS, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def _inputs(attempt):
    root = attempt.parent
    jobs, pins = heads.plan(root, study=protocol())
    course = plan.course(root)
    scripts = plan.script_pins(root)
    require(jobs == plan.jobs() and all(pins[plan.PREFIX+k] == v for k, v in scripts.items())
            and pins[plan.EXE] == plan.SIM and pins[plan.PAST] == plan.PAST_SHA
            and all(pins[p] == course.parents[name][lane]['checkpoint'] for name, lane, p in plan.paths()),
            'Changed circuit package')
    return jobs, course, scripts


def _review(files, manifest, job, course, scripts):
    """Bind each new or resumed commit to its own E849 state and PPO schedule."""
    name, root = job['name'], Path(job['outputs'][0])
    count = manifest['count']
    initial = course.parents[name]['lane0']['checkpoint']
    queue, experiment = (json.loads(files[k+'.json']) for k in ('queue', 'experiment'))
    schedules = {f'{name}-{i}': digest(files[lane+'-workload.json']) for i, lane in enumerate(LANES)}
    require(count in range(1, 2*ROUNDS+1) and manifest['initial'] == queue['parent'] == initial
            and queue['args'] == job['args'][1:] and queue['simulator'] == plan.SIM
            and queue['worker'] == scripts['native.py'] and queue['trial'] == scripts['native_trial.py']
            and queue['past'] == plan.PAST_SHA and any(g in queue['device'] for g in ('4090', '5090'))
            and schedules.items() <= WORKLOADS.items()
            and experiment == dict(parent=initial, initial=initial, workloads=schedules,
                                   seeds=list(SEEDS[name]), profile='v9-pass',
                                   teacher_free=True, simultaneous=True), 'Wrong circuit experiment')
    rows, runs = [], {}
    for slot, lane in enumerate(LANES):
        seed = SEEDS[name][slot]
        workload = schedules[f'{name}-{slot}']
        expected = course.assignment(seed, lane, workload)
        parent = expected['parent']
        cmd = [arg.replace('\\', '/') for arg in worker.command(root, slot, seed, plan.EXE, False)]
        identity = dict(args=cmd, worker=queue['worker'], torch=queue['torch'],
                        experiment=digest(files['experiment.json']), initial=parent['checkpoint'], workload=workload)
        samples = (count+1-slot)//2
        if samples:
            config = json.loads(files[lane+'/args.json'])
            require(config['checkpoint'] == cmd[3] and config['checkpoint_sha256'] == parent['checkpoint']
                    and config['workload'] == cmd[0] and config['workload_sha256'] == workload
                    and config['output'] == cmd[1] and config['seed'] == seed
                    and config['lr'] == expected['rate'] and config['epochs'] == 2
                    and config['iterations'] == ROUNDS and config['device'] == 'cuda'
                    and config['belief_mode'] == 'none' and config['ppo_no_prefill'] is True
                    and config['transfer'] is False, 'Changed circuit arguments')
        wall, segments, steps = 0., [], parent['adam_steps']
        active = 0
        for i in range(samples):
            key = f'{lane}/{i:04d}'
            marker = json.loads(files[key+'.ready.json'])
            tag = worker.CROSSOVER.verify_marker(marker, name, lane, i)
            log = marker['log']
            verified = worker.verify(log)
            audit, = (r for r in log if 'verified' in r)
            timer, decisions = log[-1], log[-4]['decisions']
            require(marker['identity'] == identity and timer['warm_rate'] == expected
                    and timer['shared']['device'] == 'cuda' and timer['effective_lr'] == expected['rate']
                    and timer['effective_entropy'] == expected['entropy'] and len(verified['passes']) == 2
                    and audit['verified'] == 432 and audit['streamed'] is True
                    and log[-3]['ppo']['choices'] == log[-2]['ppo']['choices'] == decisions > 0
                    and isfinite(marker['wall_s']) and 0 < timer['total_s'] <= marker['wall_s']-wall+1e-5,
                    'Changed circuit receipt '+key)
            wall = marker['wall_s']
            if not segments or marker['segment'] != segments[-1]:
                require(marker['segment'] not in segments, 'Noncontiguous resume')
                segments.append(marker['segment'])
            active += decisions
            steps += sum(p['backward'] for p in verified['passes'])
            arena = tag['arena']
            rows.append(dict(segment=marker['segment'], wall=wall, decisions=decisions,
                             replays=len(audit['replayed']), disputes=len(audit['disputed']),
                             batches=arena['batches'], primary=arena['neural_steps'],
                             uploaded=arena['upload_bytes'], indexed=tag['indexed']))
        runs[lane] = dict(parent=parent['checkpoint'], seed=seed, rate=expected['rate'], steps=steps,
                          games=samples*432, updates=samples, decisions=active, epochs=2, wall_s=wall,
                          segments=len(segments))
    return dict(terminal=manifest['terminal'], training=runs, **prefix_totals(rows))


def progress(attempt):
    jobs, course, scripts = _inputs(attempt)
    result = {}
    for job in jobs:
        name = job['name']
        if (attempt/(name+'.tar.gz')).exists():
            files, manifest, sha = published_window.read(attempt, job)
            result[name] = dict(archive=sha, **_review(files, manifest, job, course, scripts))
            del files
    return result


def _proof(files, hashes):
    """Run the worker's exact tape, repair and outcome checks in memory."""
    class Member(PurePosixPath):
        def exists(self):
            return str(self) in hashes

    def artifacts(folder, i):
        stem = str(folder/f'{i:04d}')
        return {ext: hashes[stem+ext] for ext in ('.json', '.choices.json', '.audit.json', '.pt',
                '.provisional.json', '.disputed.json', '.disputes.json') if stem+ext in hashes}

    access = dict(read=lambda p: json.loads(files[str(p)]), digest=lambda p: hashes[str(p)])
    check = _bind(proof._round, _recovery=_bind(proof._recovery, **access), artifacts=artifacts, **access)
    return lambda lane, *args: check(Member(lane), *args)


def _training(files, hashes, name, runs, study):
    # Combine physical files and authenticated historical commitments only
    # for proof._round. The caller separately verifies the physical endpoints.
    check = _proof(files, hashes)
    for slot, lane in enumerate(LANES):
        stats = runs[lane]
        rounds = heads.workload(files[lane+'-workload.json'], f'{name}-{slot}', protocol(),
                                links='current', strict=True)
        logs, second = [], []
        total = dict(steps=0, native_s=0., recovery_s=0., audit_s=0., iterations_s=0., replayed=0, disputed=0)
        for i, spec in enumerate(rounds):
            marker = json.loads(files[f'{lane}/{i:04d}.ready.json'])
            check(lane, i, spec, marker)
            log = marker['log']
            logs.extend(log)
            audit, update, epoch = log[0], log[-4], log[-2]['ppo']
            total['steps'] += epoch['steps']+update['forced_passes']
            total['iterations_s'] += log[-1]['total_s']
            for k in ('native_s', 'recovery_s', 'audit_s'):
                total[k] += audit[k]
            for k in ('replayed', 'disputed'):
                total[k] += len(audit[k])
            second.append(dict(iteration=i, **{k: epoch[k] for k in
                               ('choices', 'behavior_kl', 'clip_fraction', 'entropy')}))
        del rounds
        # Arena timing is emitted separately from the committed learner log.
        # Resume reprints the learner rows only for historical iterations.
        observed = map(json.loads, files[lane+'.log'].splitlines())
        require(logs == [r for r in observed if set(r) != {'arena'}], 'Changed circuit training log')
        wall = stats['wall_s']
        require(study['performance'][lane] == dict(total, wall_s=wall, games=stats['games'],
                decisions=stats['decisions'], games_s=stats['games']/wall, decisions_s=stats['decisions']/wall,
                timing_segments=stats['segments'], epoch2=second), 'Changed circuit performance')


def _clock(files, runs, study):
    clock = study['clock']
    children = clock['runs']
    starts = [r['start_iteration'] for r in children]
    require(study['panels'] == [] and study['changes'] == {} and set(study['performance']) == set(LANES)
            and clock['mode'] == 'overlap' and len(starts) == 2
            and all(type(i) is int and 0 <= i <= ROUNDS for i in starts)
            and starts[0]-starts[1] in (0, 1) and study['resumed'] is any(starts)
            and all(c['slot'] == i and c['end_iteration'] == ROUNDS for i, c in enumerate(children)),
            'Unexpected panels or incomplete circuit')
    if not study['resumed']:
        return duplex_clock.verify(clock, files, runs, rounds=ROUNDS, early=True)


def _trial(gate, name, files, study, compare):
    """Verify every tape once, including on a restart. Only score uninterrupted clocks."""
    evidence = gate.verify_archive(name, files)
    blocks = None
    if compare and not study['resumed']:
        blocks = gate.score_blocks(name, files, study['clock'], evidence)
        require(blocks, 'Missing crossover evidence')
    return evidence, blocks


def _device(attempt, job, sha, slot, course, scripts, *, compare=False):
    name = job['name']
    path = attempt/(name+'.tar.gz')
    parents = tuple(course.parents[name][k]['checkpoint'] for k in LANES)
    manifest = window.validate(path, job, terminal=True, parents=parents)
    files, hashes = heads.read_archive(path, job, sha, extended=True, curve=True)
    require(files['window.json'] == window.encode(manifest), 'Terminal changed during validation')
    study = json.loads(files['study.json'])
    summary = _review(files, manifest, job, course, scripts)
    runs = summary['training']
    totals = _clock(files, runs, study)
    _, blocks = _trial(worker.CROSSOVER, name, files, study, compare)
    _training(files, hashes | manifest['omitted'], name, runs, study)
    weights = [v for k, v in hashes.items() if k.endswith('.pt')]
    require(len(weights) == 5 and len(set(weights + [parents[1], plan.PAST_SHA] +
            list(manifest['omitted'].values()))) == 2*ROUNDS+3, 'Repeated checkpoint or reference')
    return dict(slot=slot, job=name, archive=sha, window=dict(manifest=hashes['window.json']),
                resumed=study['resumed'], totals=totals, training=runs,
                **(dict(blocks=blocks) if compare else {}),
                midpoints={lane: hashes[f'{lane}/{MID-1:04d}.pt'] for lane in LANES},
                endpoints={lane: hashes[f'{lane}/{ROUNDS-1:04d}.pt'] for lane in LANES},
                **{k: summary[k] for k in ('disputes', 'replays', 'games', 'decisions', 'uploads')})


class VerifiedTerminals:
    """One completed pair per operator process. Never load a proof from another process."""

    def __init__(self):
        self.last = None

    @staticmethod
    def key(attempt, study, jobs, parents, scripts, receipts, validator):
        bindings = json.dumps([study.manifest, study.launch, study.reference, study.seeds, jobs,
                               parents, scripts, receipts], sort_keys=True, allow_nan=False)
        return os.getpid(), validator, attempt.absolute(), bindings

    def lookup(self, key, attempt, receipts):
        saved = self.last
        if saved is None or key is None or saved[0] != key:
            return None
        # _input enforces the same physical file checks as read_archive and
        # hashes all compressed bytes before yielding. No inflated bytes are
        # needed when they match the pair already validated in this process.
        import snapshot_delta
        for name, expected in receipts.items():
            source = {}
            with snapshot_delta._input(attempt/(name+'.tar.gz'), source=source):
                require(source['source_sha256'] == expected, 'Changed terminal archive')
        return deepcopy(saved[1])

    def remember(self, key, result):
        if key is not None:
            # Publish one complete tuple to the controller and its staging threads.
            self.last = key, deepcopy(result)
        return result


_verified = VerifiedTerminals()


def report(attempt, controller=None):
    jobs, course, scripts = _inputs(attempt)
    study = protocol()
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=study)
    # Revalidate the live package, ancestry and campaign for every caller.
    # A different controller can only use the full path.
    key = None if controller is not None else _verified.key(
        attempt, study, jobs, course.parents, scripts, receipts, _device)
    prior = _verified.lookup(key, attempt, receipts)
    if prior is not None:
        return prior
    if key is not None and os.environ.get('TRACE7_VERIFY_PAIR') == '1' and attempt.parent.name in (
            'cloud-relay-e859', 'cloud-stride-e900', 'cloud-credit-e991', 'cloud-cache-e1027', 'cloud-sweep-e1100',
            'cloud-sustain-e1148', 'cloud-grow-e1201', 'cloud-reach-e1239', 'cloud-ascent-e1268', 'cloud-summit-e1293', 'cloud-traverse-e1343', 'cloud-advance-e1442', 'cloud-voyage-e1505', 'cloud-line-e1534'):
        from terminal_pair import verify
        devices = verify(attempt, key, jobs, receipts, course, scripts)
    else:
        devices = [_device(attempt, job, receipts[job['name']], i, course, scripts) for i, job in enumerate(jobs)]
    games = sum(d['games'] for d in devices)
    require(games == 414720 and len({v for d in devices for k in ('midpoints', 'endpoints')
                                   for v in d[k].values()}) == 8, 'Missing or repeated training stream')
    pooled = None
    if not any(d['resumed'] for d in devices):
        seconds = sum(d['totals']['seconds'] for d in devices)
        decisions = sum(d['decisions'] for d in devices)
        pooled = dict(games=games, gpu_seconds=seconds, games_per_gpu_hour=games*3600/seconds,
                      decisions=decisions, decisions_per_gpu_second=decisions/seconds)
    return _verified.remember(key, dict(games=games, devices=devices, pooled=pooled))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument('--progress', action='store_true')
    mode.add_argument('--controller', type=Path)
    args = cli.parse_args()
    value = progress(args.attempt) if args.progress else report(args.attempt, args.controller)
    print(json.dumps(value, allow_nan=False))
