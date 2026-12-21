"""E907. Rehearse a matched pair and a sparse restart in disposable CPU workers.

From game/ use the training Python with -IB bench/neural/forecast_rehearsal.py
--fixture --count 5 --deals --exe .neural/listener-e869/debug/trace7-sim.exe.
For a linked checkout set TRACE7_OPERATOR_GAME to the primary game directory
and put the pinned local Bun on PATH. Only E849 CPU fixture weights are read.
No real E900 endpoints are needed. No launch package is published.
"""
import argparse
import io
import json
import os
import re
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_rehearsal import compare, copy, digest, regular, require
import cloud_queue
import dual_queue
import forecast_parents as handoff
import forecast_rule
import queue_forecast
import relay_plan as source_plan
import stride_rehearsal
import stride_rule
from window_archive import encode
from window_rehearsal import checkpoint, pack, restore


def fixture():
    """Extend the checked E859 fixtures through the two lower-rate E900 assignments."""
    import torch
    manifest, earlier = stride_rehearsal.fixture()
    course = stride_rule.Course(manifest, handoff.digest(manifest))
    parents, blobs = {}, {}
    for job, (source, slot, seed, workload) in handoff.STREAMS.items():
        lane = handoff.LANES[slot]
        base = handoff.lineage(course, job)
        data = earlier[source][lane]
        require(handoff.digest(data) == base['initial'], 'Changed CPU predecessor')
        state = torch.load(io.BytesIO(data), map_location='cpu', weights_only=True)
        origin = course.assignment(seed, lane, workload)
        path = stride_rule.checkpoint(Path('.neural')/source, slot)
        state['metadata'].update(source=path.as_posix(), warm_rate=origin, games=handoff.ROUNDS*432)
        state['step'] = handoff.ROUNDS*2
        age = base['initial_steps'] + handoff.ROUNDS*(380+slot)
        group, = state['optimizer']['param_groups']
        require(group['lr'] == base['rate'], 'Changed lower-rate fixture')
        for item in state['optimizer']['state'].values():
            item['step'].fill_(age)
        out = io.BytesIO()
        torch.save(state, out)
        blob = blobs[job] = out.getvalue()
        parents[job] = dict(base, adam_steps=age, checkpoint=handoff.digest(blob),
                            archive=handoff.digest(('cpu-only-'+source).encode()))
    raw = handoff.canonical(dict(version=1, updates=handoff.ROUNDS, plan=handoff.digest(b'E900 CPU plan'),
                                 launch=handoff.digest(b'E900 CPU launch'),
                                 report=handoff.digest(b'E907 synthetic CPU fixture'), parents=parents))
    handoff.decode(raw, handoff.digest(raw))
    return raw, blobs


def workers(root, launch):
    """Keep each temporary worker on the exact package verified at assembly."""
    _, key, payload = dual_queue.plan(root)
    require(key == launch, 'Changed forecast rehearsal package')
    frozen = tuple((path.name, regular(path).read_bytes()) for path in payload[2:])
    require(all(handoff.digest(data) == digest(path) for (_, data), path in zip(frozen, payload[2:], strict=True))
            and dual_queue.plan(root)[1] == launch, 'Changed worker sources during capture')
    return frozen


def deploy(plan, root, target, exe, slot, frozen):
    reference, _, files = plan.read_plan(root)
    target.mkdir()
    plan.members(root, reference, files, overlay=target, replace={'bun', plan.EXE})
    for name, data in frozen:
        with (target/name).open('xb') as out:
            out.write(data)
    job = reference['jobs'][slot]
    require(job == plan.jobs()[slot] and cloud_queue.harness_for(job) == plan.WORKERS[2],
            'Unexpected forecast pilot')
    job['args'][-1] = str(exe)
    (target/'jobs.json').write_bytes(encode(reference))
    (target/'reports').mkdir()
    return job


def run(target, job, pin=None):
    env = dict(os.environ, CUDA_VISIBLE_DEVICES='-1', OMP_NUM_THREADS='1', MKL_NUM_THREADS='1',
               OPENBLAS_NUM_THREADS='1', TRACE7_POLICY_THREADS='1', TORCH_FORCE_WEIGHTS_ONLY_LOAD='1')
    for key, path in [('FRAME_PACK_LIBRARY', 'frame_pack.dll'), ('TRACE7_BOARD_LIBRARY', 'board_pack.dll'),
                      ('TRACE7_ENCODER_LIBRARY', 'encoder-e627/union_pack.dll'),
                      ('TRACE7_UNION_LIBRARY', 'encoder-e627/union_pack.dll'),
                      ('TRACE7_COMPACT_STREAM_LIBRARY', 'compact-e807/compact_stream.dll')]:
        env[key] = str(regular(Path('.neural')/path).resolve())
    env.pop('TRACE7_WINDOW_SHA256', None)
    if pin:
        env['TRACE7_WINDOW_SHA256'] = pin
    cmd = [sys.executable, '-B', '-u', cloud_queue.harness_for(job), *job['args'], '--smoke']
    with (target/'reports'/(job['name']+'.log')).open('xb') as out:
        subprocess.run(cmd, cwd=target, env=env, stdout=out, check=True)


def controls(worker, job):
    folder = worker/job['outputs'][1]/'dev'
    files = list(folder.iterdir())
    require(len(files) == 4 and all(re.fullmatch('[0-9a-f]{64}[.]json', path.name) for path in files),
            'Expected four development controls')
    return {path.name: digest(path) for path in files}


def pair(plan, course, root, folder, exe, slot, frozen, count, *, worker=queue_forecast):
    full, second = folder/'full', folder/'resumed'
    job = deploy(plan, root, full, exe, slot, frozen)
    name = job['name']
    source = dict(plan.paths())[name]
    require(digest(full/source) == course.parents[name]['checkpoint'], 'Unexpected CPU parent')
    run(full, job)
    _, final = pack(full, job, True, 8)
    saved, doc = checkpoint(full, folder, job, count)
    require(deploy(plan, root, second, exe, slot, frozen) == job, 'Changed replay inputs')
    pin = restore(saved, second, job, doc)
    # Copy only this job's validated non-candidate controls. Replay every
    # candidate game, including the direct and midpoint evaluations.
    baseline = controls(full, job)
    cache = Path(job['outputs'][1])/'dev'
    (second/cache).mkdir(parents=True)
    for key in baseline:
        copy(full/cache/key, second/cache/key)
    run(second, job, pin)
    require(controls(second, job) == baseline, 'Changed controls after restart')
    result = compare(full, second, job=job, verify=worker.verify)
    _, after = pack(second, job, True, 8)
    require(after['initial'] == final['initial'] and after['omitted'] == final['omitted'],
            'Changed final weight commitments')
    ages = []
    for lane in handoff.LANES:
        before, resumed = (worker.prefix(course, path/job['outputs'][0]/lane, 4, True)
                           for path in (full, second))
        require(before == resumed, 'Wrong forecast optimizer age after restart')
        ages.append(before - course.parents[name]['adam_steps'])
    print(json.dumps(dict(result, fixture=True, slot=slot, job=name, optimizer_steps=ages)), flush=True)


def rehearse(exe, slots, count=5, deals=False, *, plan=None):
    if plan is None:
        import forecast_plan as plan
    require(source_plan.operator_directory(HERE.parents[1], Path.cwd())
            and Path('.neural').resolve(strict=True) == Path('.neural').absolute(),
            'Run from game/ with a local research workspace')
    exe = regular(exe).resolve()
    with tempfile.TemporaryDirectory(dir=Path('.neural').resolve()) as tmp:
        folder = Path(tmp)
        root = folder/plan.TARGET.name
        manifest, blobs = fixture()
        course = forecast_rule.Course(manifest, handoff.digest(manifest))
        pins = plan.assemble(root, manifest, blobs)
        require(pins['plan'] != getattr(plan, 'PLAN', None) and pins['launch'] != getattr(plan, 'LAUNCH', None),
                'Fixture cannot be live')
        frozen = workers(root, pins['launch'])
        if deals:
            plan.verify(root, folder/'verify', deals=True)
        print('Verified CPU inputs', json.dumps(pins), flush=True)
        for slot in slots:
            with tempfile.TemporaryDirectory(dir=folder) as temp:
                pair(plan, course, root, Path(temp), exe, slot, frozen, count)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--fixture', action='store_true', required=True)
    cli.add_argument('--deals', action='store_true')
    cli.add_argument('--slot', type=int, choices=(0, 1))
    cli.add_argument('--count', type=int, choices=range(1, 9), default=5)
    args = cli.parse_args()
    rehearse(args.exe, range(2) if args.slot is None else [args.slot], args.count, args.deals)
