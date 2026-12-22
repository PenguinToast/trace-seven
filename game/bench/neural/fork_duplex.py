"""Disposable CPU rehearsal for both E1365 two-round treatments.

Use the training Python, CUDA hidden and pinned Bun from operator game/.
No job claims, remote calls or persistent learner output.
"""
from argparse import ArgumentParser
from contextlib import chdir
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import circuit_rehearsal
import forecast_rehearsal
import fork_overlay as overlay
import queue_fork
from span_window import _bind
from window_archive import encode

plan = overlay.fork_assignment.source.plan
HERE = Path(__file__).resolve().parent
ACTOR = '932476e76a13e91887078f55fcdb36592c222d44fcd81fb40a2b310ebdb84737'


def deploy(folder, blob, changes, device, workers):
    folder.mkdir()
    base, _, files = plan.read_plan(plan.TARGET)
    plan.members(plan.TARGET, base, files, overlay=folder, replace={'bun', plan.EXE, *changes})
    for name, data in (workers | changes).items():
        path = folder/name
        require(path.resolve().is_relative_to(folder), 'Unsafe worker path')
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as out:
            out.write(data)
    job = base['jobs'][device]
    require(job == plan.jobs()[device], 'Unexpected Traverse job')
    job['args'][-1] = str(blob)
    (folder/'jobs.json').write_bytes(encode(base))
    (folder/'reports').mkdir()
    return job


def run(folder, job, pin=None):
    with patch.object(forecast_rehearsal.cloud_queue, 'harness_for', lambda j: 'queue_fork.py'):
        forecast_rehearsal.run(folder, job, pin)


def review(folder, job, app, course):
    import torch
    root = Path(job['outputs'][0])
    proof = {}
    with chdir(folder):
        for lane in plan.adapter.LANES:
            key = job['name']+'/'+lane
            rows = [json.loads((root/lane/f'{i:04d}.ready.json').read_bytes()) for i in range(4)]
            steps = app.prefix(course, root/lane, 4, True)
            other = queue_fork.build(1-app.CROSSOVER.wave)
            try:
                other.prefix(course, root/lane, 4, True)
            except ValueError as error:
                require(str(error) == 'Changed planning assignment', 'Unexpected rejection')
            else:
                raise ValueError('Wrong wave accepted this restart')
            state = torch.load(root/lane/'0003.pt', map_location='cpu', weights_only=True)
            reports = [r['log'][-1]['planning'] for r in rows]
            require(state['metadata']['planning'] == {k: reports[-1][k] for k in ('learner', 'mode', 'pin', 'wave')}
                    and state['metadata']['teacher_free'] is True and state['metadata']['games'] == 8
                    and state['optimizer']['state'] and {int(v['step'].item()) for v in
                    state['optimizer']['state'].values()} == {steps}, 'Incorrect saved mode or optimizer age')
            proof[key] = dict(mode=reports[0]['mode'], steps=steps-course.parents[job['name']][lane]['adam_steps'],
                              roots=sum(d['roots'] for d in reports), alternatives=sum(d['alternatives'] for d in reports),
                              first={k: reports[0][k] for k in ('openings', 'common')},
                              initial={k: rows[0]['log'][-4][k] for k in ('behavior_sha256', 'rollout_sha256')},
                              targets=[r['targets'] for r in reports], cuts=[r['cuts'] for r in reports])
    return proof


def rehearse(device, waves, count):
    require(os.name == 'nt' and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Expected CPU check')
    exe = regular(HERE.parent/'rust/target/release/trace7-sim.exe')
    branch = regular(HERE.parent/'rust/target/fork-e1364/release/trace7-sim.exe')
    require(overlay.digest(exe.read_bytes()) == ACTOR and overlay.digest(branch.read_bytes()) == overlay.WINDOWS,
            'Unexpected pilot binaries')
    os.environ['TRACE7_FORK_SMOKE'] = str(branch)
    assignments = overlay.fork_assignment.checked()
    _, course, pins = plan._sealed(plan.TARGET)
    origins = regular((plan.TARGET/'origins.json').absolute()).read_bytes()
    workers = dict(forecast_rehearsal.workers(plan.TARGET, plan.LAUNCH))
    for name in ('queue_fork.py', 'fork_receipt.py'):
        workers[name] = regular(HERE/name).read_bytes()
    proofs = []
    for wave in waves:
        app = queue_fork.build(wave)
        delta = overlay.changes(wave, assignments, origins, pins)
        with TemporaryDirectory(dir=Path('.neural').resolve()) as tmp:
            full, second = Path(tmp)/'full', Path(tmp)/'resumed'
            job = deploy(full, exe, delta, device, workers)
            parents = tuple(course.parents[job['name']][lane]['checkpoint'] for lane in plan.adapter.LANES)
            print('Rehearsing', wave, job['name'], flush=True)
            run(full, job)
            proof = review(full, job, app, course)
            proofs.append(proof)
            print('Verified', json.dumps(proof), flush=True)
            if count:
                import traverse_window
                pack = _bind(circuit_rehearsal.pack, windows=traverse_window)
                resume = _bind(circuit_rehearsal.resume, plan=plan, pack=pack, run=run)
                compare = _bind(circuit_rehearsal.compare, circuit_gate=app)
                _, before = pack(full, job, 8, True, parents)
                require(job == deploy(second, exe, delta, device, workers), 'Changed worker')
                doc = resume(full, second, job, count, parents)
                compare(full/job['outputs'][0], second/job['outputs'][0], doc)
                _, after = pack(second, job, 8, True, parents)
                require(before['omitted'] == after['omitted'] and review(second, job, app, course) == proof,
                        'Different resumed planning updates')
                print('Verified restart after', count, flush=True)
    if len(proofs) == 2:
        for key in proofs[0]:
            a, b = (p[key] for p in proofs)
            require(a['first'] == b['first'] and a['initial'] == b['initial'] and
                    {a['mode'], b['mode']} == {'single', 'paired'}, 'Unmatched opening')
        print('Matched both first batches', flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--device', type=int, default=0, choices=(0, 1))
    cli.add_argument('--wave', type=int, choices=(0, 1))
    cli.add_argument('--count', type=int, default=5, choices=range(8))
    args = cli.parse_args()
    rehearse(args.device, [args.wave] if args.wave is not None else [0, 1], args.count)
