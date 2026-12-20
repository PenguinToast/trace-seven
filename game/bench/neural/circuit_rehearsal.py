"""Exercise E851 on CPU in a disposable workspace. Never publish a package.

--fixture uses four recorded local E849 CPU weights. It substitutes endpoint
counters and origin records only for testing the handoff before E849 closes.
Default to the sealed E851 inputs, with no substitutions for their weights.
"""
import argparse
from contextlib import chdir
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_rehearsal import INITIAL, copy, digest, read, regular, require
import circuit_gate
import circuit_plan as plan
import circuit_window as windows
import cloud_queue
import dual_queue
import panel_pair_proof as proof
import queue_pack
from segment_plan import members, read_plan
from window_rehearsal import restore


LOCAL = (
    'c2bc394afd0cd26d0e3b20d24f2cd33c48e0dc0ebf8062d6826256688b33e0e7',
    '7a52ce33e0502aed957a2f4f0e3742e93312754f846babd694ebc2e0ceca9db4',
    '5fafc456a8da35a2620d814a44828b63477c7932a766408ebaff98fc1bdd4b5c',
    '5c3e96a10d1cfc65aaa71ba41f55de4169532194731251e777bc81ec9e521114',
)


def fixture():
    """Use only these locally recorded files. No deserialization of external archives."""
    import torch
    handoff = plan.parents
    parents, blobs = {}, {}
    for (name, lane, _), pin in zip(plan.paths(), LOCAL, strict=True):
        letter, slot = name[-1], int(lane[-1])
        job = 'frontier-'+letter
        root = Path(f'.neural/rehearse-e849{letter}/full/.neural')/job
        raw = regular(root/lane/f'{slot+1:04d}.pt').read_bytes()
        require(handoff.digest(raw) == pin, 'Changed local E849 CPU fixture')
        state = torch.load(io.BytesIO(raw), map_location='cpu', weights_only=True)
        seed = plan.source.SEEDS[job][slot]
        workload = plan.source.WORKLOADS[f'{job}-{slot}']
        origin = plan.source.adapter.assignment(seed, lane, workload)
        state['metadata'].update(source=f'.neural/{job}/scratch.pt', warm_rate=origin, games=17280)
        state['step'] = 80
        out = io.BytesIO()
        torch.save(state, out)
        blob = blobs.setdefault(name, {})[lane] = out.getvalue()
        age, = {int(v['step'].item()) for v in state['optimizer']['state'].values()}
        parents.setdefault(name, {})[lane] = dict(
            job=job, lane=slot, seed=seed, workload=workload, origin=origin, update=40, adam_steps=age,
            archive=handoff.digest(('cpu-'+job).encode()), worker=handoff.WORKER,
            initial=origin['parent']['checkpoint'], checkpoint=handoff.digest(blob))
    return handoff.canonical(dict(version=1, updates=240, plan=handoff.PLAN, launch=handoff.LAUNCH,
                                  report=handoff.digest(b'CPU fixture only'), parents=parents)), blobs


def deploy(root, target, exe, slot, launch):
    reference, _, files = read_plan(root)
    _, key, payload = dual_queue.plan(root)
    require(key == launch, 'Changed E851 worker')
    target.mkdir()
    members(root, reference, files, overlay=target, replace={'bun', plan.EXE})
    for p in payload[2:]:
        copy(p, target/p.name)
    job = reference['jobs'][slot]
    require(job == plan.jobs()[slot] and cloud_queue.harness_for(job) == 'queue_circuit.py',
            'Unexpected E851 pilot')
    job['args'][-1] = str(exe)
    (target/'jobs.json').write_bytes(windows.encode(reference))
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
    cmd = [sys.executable, '-B', '-u', 'queue_circuit.py', *job['args'], '--smoke']
    with (target/'reports'/(job['name']+'.log')).open('xb') as out:
        subprocess.run(cmd, cwd=target, env=env, stdout=out, check=True)


def pack(target, job, count, terminal, parents):
    with chdir(target):
        stamp = windows.native_snapshot(job, terminal, 0, vars(queue_pack), rounds=4, mid=1)
    path = target/'snapshot.tar.gz'
    require(stamp == dict(count=count, sha256=digest(path)), 'Changed archive')
    doc = windows.validate(path, job, terminal=terminal, rounds=4, mid=1, parents=parents)
    require(doc['count'] == count, 'Changed committed count')
    return path, doc


def resume(full, target, job, count, parents):
    """Simulate an interruption after a strict prefix of the complete local run."""
    root = Path(job['outputs'][0])
    with tempfile.TemporaryDirectory(dir=target.parent) as tmp:
        worker = Path(tmp)
        (worker/root).mkdir(parents=True)
        (worker/'reports').mkdir()
        (worker/'reports'/(job['name']+'.log')).write_bytes(b'partial')
        for name, _, path in plan.paths():
            if name == job['name']:
                (worker/path).parent.mkdir(parents=True, exist_ok=True)
                copy(full/path, worker/path)
        for name in INITIAL:
            copy(full/root/name, worker/root/name)
        for lane in ('lane0', 'lane1'):
            (worker/root/lane).mkdir()
            copy(full/root/lane/'args.json', worker/root/lane/'args.json')
        for i in range(count):
            lane = f'lane{i%2}'
            for path in (full/root/lane).glob(f'{i//2:04d}.*'):
                copy(path, worker/root/lane/path.name)
        path, doc = pack(worker, job, count, False, parents)
        pin = restore(path, target, job, doc)
    run(target, job, pin)
    return doc


def compare(first, second, doc):
    for root, resumed in ((first, False), (second, True)):
        result = read(root/'study.json')
        expected = [(doc['count']+1)//2, doc['count']//2] if resumed else [0, 0]
        require(result['resumed'] is resumed and result['panels'] == [] and result['changes'] == {}
                and [r['start_iteration'] for r in result['clock']['runs']] == expected,
                'Unexpected online panels or restart offsets')
    for name in INITIAL:
        require(digest(first/name) == digest(second/name), 'Changed input or initial CPU weight')
    for i in range(8):
        lane, j = f'lane{i%2}', i//2
        stem = f'{lane}/{j:04d}'
        path = stem+'.ready.json'
        a, b = read(first/path), read(second/path)
        # Recomputed audits include wall time. _round checks each against
        # its own original digest and compares the timing-free evidence.
        require(a['identity'] == b['identity'] and a['files']['.pt'] == b['files']['.pt']
                and (i >= doc['count'] or digest(first/path) == digest(second/path)),
                'Changed CPU restart commitments at '+stem)
        if stem+'.pt' in doc['omitted']:
            require(not os.path.lexists(second/(stem+'.pt')) and
                    doc['omitted'][stem+'.pt'] == digest(first/(stem+'.pt')), 'Changed sparse omission')
        else:
            spec = read(first/(lane+'-workload.json'))['rounds'][j]
            require(proof._round(first/lane, j, spec, a)[0] == proof._round(second/lane, j, spec, b)[0]
                    and circuit_gate.verify(a['log']) == circuit_gate.verify(b['log']),
                    'Changed CPU trajectory or optimizer replay at '+stem)


def rehearse(exe, slots, count, synthetic, deals):
    with tempfile.TemporaryDirectory(dir=Path('.neural').resolve()) as tmp:
        folder = Path(tmp)
        if synthetic:
            root = folder/plan.TARGET.name
            pins = plan.assemble(root, *fixture())
            require(pins['plan'] != plan.PLAN and pins['launch'] != plan.LAUNCH, 'Fixture cannot be live')
        else:
            root = plan.TARGET
            pins = plan._sealed(root)[0]
        if deals:
            plan.verify(root, folder/'verify', deals=True)
        print('Verified CPU inputs', json.dumps(pins), flush=True)
        for slot in slots:
            with tempfile.TemporaryDirectory(dir=folder) as temp:
                full, target = Path(temp)/'full', Path(temp)/'resumed'
                job = deploy(root, full, exe, slot, pins['launch'])
                parents = tuple(digest(full/p) for name, _, p in plan.paths() if name == job['name'])
                run(full, job)
                _, final = pack(full, job, 8, True, parents)
                require(deploy(root, target, exe, slot, pins['launch']) == job, 'Changed pilot job')
                doc = resume(full, target, job, count, parents)
                output = job['outputs'][0]
                compare(full/output, target/output, doc)
                _, after = pack(target, job, 8, True, parents)
                require(final['omitted'] == after['omitted'], 'Changed omitted commitments')
                print(json.dumps(dict(slot=slot, fixture=synthetic, restored=count, omitted=len(doc['omitted']),
                                      reproduced=8-count, parents=parents)), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--fixture', action='store_true')
    cli.add_argument('--deals', action='store_true')
    cli.add_argument('--slot', type=int, choices=(0, 1))
    cli.add_argument('--count', type=int, choices=range(1, 9), default=5)
    args = cli.parse_args()
    rehearse(regular(args.exe).resolve(), range(2) if args.slot is None else [args.slot],
             args.count, args.fixture, args.deals)
