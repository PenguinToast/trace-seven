"""Exercise a complete E449 sparse restart using only local CPU smoke checkpoints.

From game/ with the training Python, Bun and CPU packing libraries, supply a
fresh direct child of .neural and a locally built Windows --exe.
"""
import argparse
from contextlib import chdir
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import sys
import subprocess
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import checkpoint_rehearsal as prior
from checkpoint_window import digest, regular, require
import cloud_queue
import dual_queue
import queue_pack
from segment_plan import members, read_plan
import window_archive as archive
import window_plan


def deploy(target, exe, *, plan=window_plan, slot=0):
    reference, _, files = read_plan(plan.TARGET)
    _, key, payload = dual_queue.plan(plan.TARGET)
    require(key == plan.LAUNCH, 'Changed sparse training plan')
    target.mkdir()
    members(plan.TARGET, reference, files, overlay=target, replace={'bun', plan.EXE})
    for src in payload[2:]:
        prior.copy(src, target/src.name)
    job = reference['jobs'][slot]
    driver = {'window_plan': 'queue_window_curve.py', 'late_plan': 'queue_late.py', 'tail_plan': 'queue_tail.py',
              'mix_plan': 'queue_mix.py', 'warm_plan': 'queue_warm.py', 'soft_plan': 'queue_soft.py',
              'pairing_plan': 'queue_pairing.py', 'trace_plan': 'queue_trace.py',
              'order_plan': 'queue_order.py', 'peer_plan': 'queue_peer.py',
              'span_plan': 'queue_span.py', 'range_plan': 'queue_range.py', 'switch_plan': 'queue_switch.py',
              'group_plan': 'queue_group.py', 'phase_weight_plan': 'queue_phase.py',
              'baseline_plan': 'queue_baseline.py', 'tiling_plan': 'queue_tiling.py',
              'shared_plan': 'queue_shared.py', 'mechanics_plan': 'queue_mechanics.py',
              'balance_plan': 'queue_balance.py', 'menu_cost_plan': 'queue_menu_cost.py',
              'frontier_plan': 'queue_frontier.py', 'stream_plan': 'queue_stream.py',
              'interaction_plan': 'queue_interaction.py'}[plan.__name__]
    require(job['args'][-1] == plan.EXE and cloud_queue.harness_for(job) == driver,
            'Unexpected sparse training command')
    job['args'][-1] = str(exe)
    (target/'jobs.json').write_bytes(archive.encode(reference))
    (target/'reports').mkdir()
    return job


def run(target, job, pin=None):
    driver = cloud_queue.harness_for(job)
    command = [sys.executable, '-B', '-u', driver, *job['args'], '--smoke']
    env = dict(os.environ, CUDA_VISIBLE_DEVICES='-1', OMP_NUM_THREADS='1', MKL_NUM_THREADS='1')
    if driver in ('queue_shared.py', 'queue_mechanics.py', 'queue_balance.py', 'queue_menu_cost.py',
                  'queue_interaction.py', 'queue_stream.py', 'queue_frontier.py'):
        if driver in ('queue_stream.py', 'queue_frontier.py'):
            env['TRACE7_COMPACT_STREAM_LIBRARY'] = str(regular(Path('.neural/compact-e807/compact_stream.dll')).resolve())
        env['TRACE7_ENCODER_LIBRARY'] = str(regular(Path('.neural/encoder-e627/union_pack.dll')).resolve())
        env['TORCH_FORCE_WEIGHTS_ONLY_LOAD'] = '1'
    env.pop('TRACE7_WINDOW_SHA256', None)
    if pin:
        env['TRACE7_WINDOW_SHA256'] = pin
    with (target/'reports'/(job['name']+'.log')).open('xb') as out, (target/'worker.err').open('xb') as err:
        subprocess.run(command, env=env, stdout=out, stderr=err, cwd=target, check=True)


def pack(target, job, terminal, count):
    transport = cloud_queue.window_validator(job)
    with chdir(target):
        stamp = transport.native_snapshot(job, terminal, 0, vars(queue_pack), rounds=4, mid=1)
    path = target/'snapshot.tar.gz'
    require(stamp == dict(count=count, sha256=digest(path)), 'Changed archive')
    doc = transport.validate(path, job, terminal=terminal, rounds=4, mid=1)
    require(doc['count'] == count, 'Unexpected committed count')
    return path, doc


def checkpoint(full, folder, job, count):
    """Re-create a commit boundary with all completed weights still present on the sender."""
    with tempfile.TemporaryDirectory(dir=folder) as tmp:
        wd = Path(tmp)
        root = Path(job['outputs'][0])
        dest = wd/root
        dest.mkdir(parents=True)
        (wd/'reports').mkdir()
        (wd/'reports'/(job['name']+'.log')).write_bytes(b'partial')
        for name in prior.INITIAL:
            prior.copy(full/root/name, dest/name)
        for i in (0, 1):
            lane = f'lane{i}'
            (dest/lane).mkdir()
            prior.copy(full/root/lane/'args.json', dest/lane/'args.json')
        for index in range(count):
            lane = f'lane{index%2}'
            for p in (full/root/lane).glob(f'{index//2:04d}.*'):
                prior.copy(p, dest/lane/p.name)
        path, doc = pack(wd, job, False, count)
        saved = folder/f'partial-{count}.tar.gz'
        path.replace(saved)
        return saved, doc


def restore(path, target, job, doc):
    # Only called on the archive created above in this fresh invocation.
    root = Path(job['outputs'][0])
    require(not os.path.lexists(target/root), 'Refusing to overwrite a worker')
    with tarfile.open(path, 'r:gz') as tar:
        for member in tar:
            if member.name == 'reports/'+job['name']+'.log':
                continue
            name = Path(member.name)
            require(member.isreg() and name.is_relative_to(root) and '..' not in name.parts,
                    'Unexpected partial member')
            out = target/name
            out.parent.mkdir(parents=True, exist_ok=True)
            with tar.extractfile(member) as src, out.open('xb') as dst:
                shutil.copyfileobj(src, dst)
    pin = sha256(archive.encode(doc)).hexdigest()
    require(digest(target/root/'window.json') == pin, 'Wrong manifest digest')
    return pin


def compare(full, resumed, job):
    driver = cloud_queue.harness_for(job)
    if driver in ('queue_shared.py', 'queue_mechanics.py', 'queue_balance.py', 'queue_menu_cost.py',
                  'queue_interaction.py'):
        import shared_epoch
        return prior.compare(full, resumed, job=job, verify=shared_epoch.verify)
    if driver in ('queue_stream.py', 'queue_frontier.py'):
        import stream_epoch
        return prior.compare(full, resumed, job=job, verify=stream_epoch.verify)
    if driver == 'queue_peer.py':
        # The referee retains both seats. A frozen seat does not contribute
        # observations to either optimizer pass, including after restore.
        import peer_results
        import queue_peer
        import checkpoint_window
        root = Path(job['outputs'][0])
        count = json.loads((resumed/root/'window.json').read_bytes())['count']
        job_sha = sha256(archive.encode(job)).hexdigest()
        record = checkpoint_window.committed(full/root, count, rounds=4, mid=1)
        record.update(version=2, job_sha256=job_sha, terminal=False)
        review = checkpoint_window.reviewer(resumed/root, sha256(archive.encode(record)).hexdigest(),
                                            rounds=4, mid=1, job_sha256=job_sha)
        require(peer_results.smoke(full/root) == peer_results.smoke(resumed/root, review=review),
                'Changed learner or peer exposure on restart')
        with queue_peer.round_proof():
            return prior.compare(full, resumed, job=job)
    return prior.compare(full, resumed, job=job)


def verify_recovery(full, resumed, job, final):
    result = compare(full, resumed, job)
    path, after = pack(resumed, job, True, 8)
    require(after['initial'] == final['initial'] and after['omitted'] == final['omitted'],
            'Changed final weight commitments')
    return dict(result, terminal_bytes=path.stat().st_size)


def rehearsal(folder, exe, counts, *, plan=window_plan, slot=0):
    require(folder.parent == Path('.neural') and folder.absolute() == folder.resolve()
            and Path.cwd() == HERE.parents[1], 'Expected fresh directory in game/.neural')
    folder.mkdir()
    folder = folder.resolve()
    full = folder/'full'
    job = deploy(full, exe, plan=plan, slot=slot)
    run(full, job)
    _, final = pack(full, job, True, 8)
    print('Uninterrupted CPU reference verified', flush=True)
    for count in counts:
        saved, doc = checkpoint(full, folder, job, count)
        resumed = folder/f'resumed-{count}'
        require(deploy(resumed, exe, plan=plan, slot=slot) == job, 'Changed replay inputs')
        run(resumed, job, restore(saved, resumed, job, doc))
        result = verify_recovery(full, resumed, job, final)
        print(json.dumps(dict(result, partial_bytes=saved.stat().st_size)), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory', type=Path)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--counts', type=int, nargs='+', choices=range(1, 9), default=[5, 6, 8])
    group = p.add_mutually_exclusive_group()
    group.add_argument('--pairing', action='store_true', help='Use E494 paired and ordinary registrations')
    group.add_argument('--warm', action='store_true', help='Use E475 parents with the restricted weights reader')
    group.add_argument('--peer', choices=('ab', 'cd'), help='Use the E541 fixed and rotating Scratch peers')
    group.add_argument('--span', action='store_true', help='Continue E475 parents on independent deal streams')
    group.add_argument('--range', action='store_true', help='Rehearse E712 long Scratch continuations')
    group.add_argument('--switch', action='store_true', help='Use E546 warm continuations on CPU')
    group.add_argument('--group', action='store_true', help='Exercise E549 entropy and paired panels')
    group.add_argument('--baseline', action='store_true', help='Exercise E565 lagged Runner baseline')
    group.add_argument('--tiling', action='store_true', help='Exercise E599 shifted second PPO pass')
    group.add_argument('--mechanics', action='store_true', help='Exercise E770 both shared PPO arms')
    group.add_argument('--balance', action='store_true', help='Exercise E786 balanced and ordinary PPO')
    group.add_argument('--late', action='store_true', help='Exercise E834 delayed Scratch origins')
    group.add_argument('--stream', action='store_true', help='Exercise E844 independent streamed staging')
    group.add_argument('--frontier', action='store_true', help='Exercise E849 continuation and staging')
    group.add_argument('--interaction', action='store_true', help='Exercise E815 diagonal readout and handoff')
    group.add_argument('--cost', action='store_true', help='Exercise E803 menu credit and readback crossover')
    group.add_argument('--shared', action='store_true', help='Exercise E721 shared and dense PPO')
    group.add_argument('--phase', action='store_true', help='Exercise E556 actor weights and paired panels')
    group.add_argument('--soft', action='store_true', help='Use E484 matched critic losses')
    group.add_argument('--order', action='store_true', help='Use E521 seat interleaving')
    group.add_argument('--trace', action='store_true', help='Use E513 matched Runner credit traces')
    group.add_argument('--mix', action='store_true', help='Use E465 matched credit and its control')
    group.add_argument('--tail', action='store_true', help='Use E455 matched exploration and its control')
    p.add_argument('--slot', type=int, choices=(0, 1), default=0)
    args = p.parse_args()
    if args.pairing:
        import pairing_plan as plan
    elif args.warm:
        import warm_plan as plan
        os.environ['TORCH_FORCE_WEIGHTS_ONLY_LOAD'] = '1'
    elif args.group:
        import group_plan as plan
        os.environ['TORCH_FORCE_WEIGHTS_ONLY_LOAD'] = '1'
    elif args.tiling:
        import tiling_plan as plan
        os.environ['TORCH_FORCE_WEIGHTS_ONLY_LOAD'] = '1'
    elif args.mechanics:
        import mechanics_plan as plan
    elif args.balance:
        import balance_plan as plan
    elif args.late:
        import late_plan as plan
    elif args.frontier:
        import frontier_plan as plan
    elif args.stream:
        import stream_plan as plan
    elif args.interaction:
        import interaction_plan as plan
    elif args.cost:
        import menu_cost_plan as plan
    elif args.shared:
        import shared_plan as plan
    elif args.baseline:
        import baseline_plan as plan
        os.environ['TORCH_FORCE_WEIGHTS_ONLY_LOAD'] = '1'
    elif args.phase:
        import phase_weight_plan as plan
        os.environ['TORCH_FORCE_WEIGHTS_ONLY_LOAD'] = '1'
    elif args.switch:
        import switch_plan as plan
        os.environ['TORCH_FORCE_WEIGHTS_ONLY_LOAD'] = '1'
    elif args.span:
        import span_plan as plan
        os.environ['TORCH_FORCE_WEIGHTS_ONLY_LOAD'] = '1'
    elif args.range:
        import range_plan as plan
        os.environ['TORCH_FORCE_WEIGHTS_ONLY_LOAD'] = '1'
    elif args.peer:
        import peer_plan
        plan = peer_plan.study(args.peer)
        os.environ['TORCH_FORCE_WEIGHTS_ONLY_LOAD'] = '1'
    elif args.order:
        import order_plan as plan
    elif args.trace:
        import trace_plan as plan
    elif args.soft:
        import soft_plan as plan
    elif args.mix:
        import mix_plan as plan
    elif args.tail:
        import tail_plan as plan
    else:
        plan = window_plan
    rehearsal(args.directory, regular(args.exe).resolve(), args.counts, plan=plan, slot=args.slot)
