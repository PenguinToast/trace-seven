"""E900. Exercise a complete and a resumed CPU run in temporary directories.

From game/ use the training Python with -IB bench/neural/stride_rehearsal.py
--fixture --count 5 --deals --exe .neural/listener-e869/debug/trace7-sim.exe.
For a linked checkout, set TRACE7_OPERATOR_GAME to the primary game directory
and put the pinned local Bun on PATH. Only the four E849 local CPU fixtures
are loaded. E859 supplies signed assignments. This cannot publish a package.
"""
import argparse
import io
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_rehearsal import copy, read, regular, require
import circuit_rehearsal as prior
import cloud_queue
import dual_queue
import queue_stride
import relay_plan as source_plan
import stride_plan as plan
import stride_window as windows
from segment_plan import members, read_plan
from span_window import _bind


def fixture():
    """Model E859 endpoint counters without deserializing any E859 weights."""
    import torch
    handoff = plan.parents
    signed, course, pins = source_plan._sealed(source_plan.TARGET)
    require((signed['plan'], signed['launch'], signed['inputs'], signed['origins'], pins['native.py']) ==
            (handoff.PLAN, handoff.LAUNCH, handoff.INPUTS, handoff.MANIFEST, handoff.WORKER),
            'Changed E859 source')
    parents, blobs = {}, {}
    for (job, lane, _), pin in zip(plan.paths(), prior.LOCAL, strict=True):
        base = handoff.lineage(course, job, lane)
        source, slot, letter = base['job'], base['lane'], job[-1]
        root = Path(f'.neural/rehearse-e849{letter}/full/.neural/frontier-{letter}')
        raw = regular(root/lane/f'{slot+1:04d}.pt').read_bytes()
        require(handoff.digest(raw) == pin, 'Changed local E849 CPU weight')
        state = torch.load(io.BytesIO(raw), map_location='cpu', weights_only=True)
        origin = course.assignment(base['seed'], lane, base['workload'])
        path = source_plan.adapter.checkpoint(Path('.neural')/source, slot)
        state['metadata'].update(source=path.as_posix(), warm_rate=origin, games=handoff.ROUNDS*432)
        state['step'] = handoff.ROUNDS*2
        # Different cumulative ages deliberately catch cross-lane restores.
        # Retain the original CPU weights and both moments of every parameter.
        age = base['initial_steps'] + handoff.ROUNDS*(380+slot)
        optimizer = state['optimizer']
        group, = optimizer['param_groups']
        group['lr'] = base['rate']
        for item in optimizer['state'].values():
            item['step'].fill_(age)
        out = io.BytesIO()
        torch.save(state, out)
        blob = blobs.setdefault(job, {})[lane] = out.getvalue()
        parents.setdefault(job, {})[lane] = dict(base, adam_steps=age, checkpoint=handoff.digest(blob),
                                                 archive=handoff.digest(('cpu-only-'+source).encode()))
    raw = handoff.canonical(dict(version=1, updates=plan.ROUNDS, plan=handoff.PLAN, launch=handoff.LAUNCH,
                                 report=handoff.digest(b'E900 synthetic CPU fixture'), parents=parents))
    handoff.decode(raw, handoff.digest(raw))
    return raw, blobs


def deploy(root, target, exe, slot, launch):
    reference, _, files = read_plan(root)
    _, key, payload = dual_queue.plan(root)
    require(key == launch and launch != plan.LAUNCH, 'Unexpected stride rehearsal package')
    target.mkdir()
    members(root, reference, files, overlay=target, replace={'bun', plan.EXE})
    for path in payload[2:]:
        copy(path, target/path.name)
    job = reference['jobs'][slot]
    require(job == plan.jobs()[slot] and cloud_queue.harness_for(job) == 'queue_stride.py',
            'Unexpected stride pilot')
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
    cmd = [sys.executable, '-B', '-u', 'queue_stride.py', *job['args'], '--smoke']
    with (target/'reports'/(job['name']+'.log')).open('xb') as out:
        subprocess.run(cmd, cwd=target, env=env, stdout=out, check=True)


pack = _bind(prior.pack, windows=windows)
resume = _bind(prior.resume, plan=plan, pack=pack, run=run)
_compare = _bind(prior.compare, circuit_gate=queue_stride)


def compare(first, second, doc):
    _compare(first, second, doc)
    for root in (first, second):
        for i in range(8):
            path = root/f'lane{i%2}'/f'{i//2:04d}.ready.json'
            queue_stride.CROSSOVER.verify_receipt(path, read(path), smoke=True)


_rehearse = _bind(prior.rehearse, plan=plan, fixture=fixture, deploy=deploy, run=run,
                  pack=pack, resume=resume, compare=compare)


def rehearse(exe, slots, count=5, deals=False):
    require(source_plan.operator_directory(HERE.parents[1], Path.cwd())
            and Path('.neural').resolve(strict=True) == Path('.neural').absolute(),
            'Run from game/ with a local research workspace')
    _rehearse(regular(exe).resolve(), slots, count, True, deals)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--fixture', action='store_true', help='Use only synthetic CPU parents (always enabled).')
    cli.add_argument('--deals', action='store_true')
    cli.add_argument('--slot', type=int, choices=(0, 1))
    cli.add_argument('--count', type=int, choices=range(1, 9), default=5)
    args = cli.parse_args()
    rehearse(args.exe, range(2) if args.slot is None else [args.slot], args.count, args.deals)
