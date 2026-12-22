"""Disposable E1456 two-round training comparison on the trusted CPU operator.

Use fork_persistent.py with the E1366 rehearsal environment. Build only in
memory and local temporary directories. No edits to the frozen packages,
evaluation engine, paired algorithm, or live trainer. Never claim a GPU.
"""
from argparse import ArgumentParser
from contextlib import contextmanager
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import perf_counter
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import digest, regular, require
import circuit_rehearsal as replay
import fork_duplex as pilot
import fork_overlay as base
from fork_overlay import replace
import queue_fork as queue
from span_window import _bind
import traverse_window


def session_sources():
    # Use the same persistent verifier as the E1408 reference but import
    # only the archived audit library. No second load of the trainer.
    server = base.source('offline/fork_session.ts').replace(
        "'../../../", "'../bounded-ab-source/").replace("'../../rust/", "'../bounded-ab-source/bench/rust/")
    require("'../../" not in server and "'./fork_stop.ts'" in server, 'Unexpected split referee imports')
    session = replace(base.source('fork_session.py'), 'from checkpoint_window import require',
                      'from fork_primitives import require')
    session = replace(session, 'from native import POLICY_LIMIT', 'from native_audit import POLICY_LIMIT')
    session = replace(session, "Path(__file__).resolve().parent/'offline/fork_session.ts'",
                      "Path('.neural/fork-source/fork_session.ts').resolve(strict=True)")
    return session, server


def wires(trainer, learner):
    # One pool per trainer lifetime. Session starts no subprocess until
    # the first alternative. Stop it on every normal or exceptional exit.
    trainer = replace(trainer, 'def _train(args, audit_session):', '''def _train(args, audit_session):
    from fork_resume import Session
    with Session(min(args.audit_workers, 6)) as alternatives:
        return _iterate(args, audit_session, alternatives)


def _iterate(args, audit_session, alternatives):''')
    trainer = replace(trainer, 'observer, planning, sim, results, checked, sequences, model, graphs, args)',
                      'observer, planning, sim, results, checked, sequences, model, graphs, args, alternatives)')
    learner = replace(learner, 'sequences, net, graphs, args):', 'sequences, net, graphs, args, session):')
    learner = replace(learner, 'net.eval(), binary(args.device), sim.workload,',
                      'session, net.eval(), binary(args.device), sim.workload,')
    learner = replace(learner, "else None, workers=min(args.audit_workers, 6))", "else None)")
    return trainer, learner


@contextmanager
def candidate(delta, workers):
    """Keep the changed worker identity separate even when a checkpoint is identical."""
    prefix = pilot.plan.PREFIX
    session, server = session_sources()
    server_path = base.PRIVATE+'fork_session.ts'
    updated = dict(delta)
    trainer, learner = wires(*(delta[prefix+name].decode() for name in ('native.py', 'fork_learner.py')))
    changes = {'native.py': trainer, 'fork_learner.py': learner, 'fork_resume.py': session}
    pins = json.loads(delta[prefix+'circuit_pins.json'])
    for name, text in changes.items():
        compile(text, name, 'exec')
        key = prefix+name
        require(base.digest(delta[key]) == queue.SOURCES[name] == pins[name], 'Wrong original '+name)
        updated[key] = text.encode()
        pins[name] = base.digest(updated[key])
    updated[prefix+'circuit_pins.json'] = pilot.plan.parents.canonical(pins)
    require(server_path not in delta, 'Already using a persistent replay')
    updated[server_path] = server.encode()
    script = workers['queue_fork.py'].decode()
    inputs = {server_path: base.digest(updated[server_path])}
    code = {name: pins[name] for name in changes}
    anchor = 'class Gate(sweep_gate.Gate):'
    script = replace(script, anchor, f'SOURCES.update({code!r})\nSUPPLEMENT.update({inputs!r})\n\n\n'+anchor)
    compile(script, 'queue_fork.py', 'exec')
    with patch.dict(queue.SOURCES, code), patch.dict(queue.SUPPLEMENT, inputs):
        require(all(base.digest(updated[name]) == pin for name, pin in queue.SUPPLEMENT.items())
                and all(pins[k] == v for k, v in queue.SOURCES.items()), 'Incomplete overlay')
        yield updated, workers | {'queue_fork.py': script.encode()}


def matches(original, trial, job):
    """Verify all emitted model/AdamW bytes and ordinary choices, across both histories."""
    stamps = []
    for lane in pilot.plan.adapter.LANES:
        for j in range(4):
            stem = Path(job['outputs'][0])/lane/f'{j:04d}'
            def read(folder):
                marker = json.loads(regular(folder/stem.with_suffix('.ready.json')).read_bytes())
                evidence = {}
                for suffix in ('.pt', '.json', '.choices.json'):
                    pin = digest(regular(folder/stem.with_suffix(suffix)))
                    require(pin == marker['files'][suffix], 'Changed local output')
                    evidence[suffix] = pin
                data = marker['log']
                entry = data[-1]['planning']
                cost = entry['cost']
                return dict(files=evidence, rollout=queue.fork_receipt.initial(data[-4]),
                            targets=entry['targets'], openings=entry['openings'], cuts=entry['cuts'],
                            common=entry['common'], rows=entry['rows'], games=entry['games'],
                            extra=entry['alternatives'], terminals=entry['terminals'],
                            repairs=None if cost is None else cost['replayed'])
            a, b = read(original), read(trial)
            require(a == b, 'Different optimizer, rollout or target at '+str(stem))
            stamps.append(a)
    return stamps


def exercise(device, wave, count):
    require(os.name == 'nt' and os.environ['CUDA_VISIBLE_DEVICES'] == '-1', 'CPU operator only')
    exe = regular(pilot.HERE.parent/'rust/target/release/trace7-sim.exe')
    branch = regular(pilot.HERE.parent/'rust/target/fork-e1364/release/trace7-sim.exe')
    require(digest(exe) == pilot.ACTOR and digest(branch) == base.WINDOWS, 'Wrong simulator')
    plan = pilot.plan
    assignments = base.fork_assignment.checked()
    _, course, pins = plan._sealed(plan.TARGET)
    origins = regular((plan.TARGET/'origins.json').absolute()).read_bytes()
    workers = dict(pilot.forecast_rehearsal.workers(plan.TARGET, plan.LAUNCH))
    for name in ('queue_fork.py', 'fork_receipt.py'):
        workers[name] = regular(pilot.HERE/name).read_bytes()
    delta = base.changes(wave, assignments, origins, pins)
    mode = queue.fork_receipt.ORDER[plan.jobs()[device]['name']][wave]
    with patch.dict(os.environ, TRACE7_FORK_SMOKE=str(branch)), TemporaryDirectory(dir=Path('.neural').resolve()) as tmp:
        serial, full, second = (Path(tmp)/s for s in ('serial', 'overlap', 'restart'))
        job = pilot.deploy(serial, exe, delta, device, workers)
        print('Checking', job['name'], mode, 'wave', wave, flush=True)
        started = perf_counter()
        pilot.run(serial, job)
        original_s = perf_counter()-started
        control = pilot.review(serial, job, queue.build(wave), course)
        print('Original verified', round(original_s, 2), flush=True)
        with candidate(delta, workers) as (payload, scripts):
            app = queue.build(wave)
            require(pilot.deploy(full, exe, payload, device, scripts) == job, 'Job drift')
            started = perf_counter()
            pilot.run(full, job)
            trial_s = perf_counter()-started
            proof = pilot.review(full, job, app, course)
            require(proof == control, 'Changed verification or paired targets')
            stamps = matches(serial, full, job)
            print('All updates matched', round(trial_s, 2), flush=True)
            parents = tuple(course.parents[job['name']][lane]['checkpoint'] for lane in plan.adapter.LANES)
            pack = _bind(replay.pack, windows=traverse_window)
            resume = _bind(replay.resume, plan=plan, pack=pack, run=pilot.run)
            compare = _bind(replay.compare, circuit_gate=app)
            _, before = pack(full, job, 8, True, parents)
            require(job == pilot.deploy(second, exe, payload, device, scripts), 'Changed restart worker')
            doc = resume(full, second, job, count, parents)
            compare(full/job['outputs'][0], second/job['outputs'][0], doc)
            _, after = pack(second, job, 8, True, parents)
            require(before['omitted'] == after['omitted'] and pilot.review(second, job, app, course) == proof,
                    'Changed resumed result')
            print(json.dumps(dict(device=device, wave=wave, mode=mode, restart=count,
                examples=sum(s['games'] for s in stamps), alternatives=sum(s['extra'] for s in stamps),
                terminal=sum(s['terminals'] for s in stamps), evidence=base.digest(pilot.encode(stamps)),
                worker=queue.SOURCES['native.py'], original_s=original_s, trial_s=trial_s)), flush=True)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('--device', type=int, default=0, choices=(0, 1))
    parser.add_argument('--wave', type=int, default=0, choices=(0, 1))
    parser.add_argument('--count', type=int, default=5, choices=range(1, 8))
    exercise(**vars(parser.parse_args()))
