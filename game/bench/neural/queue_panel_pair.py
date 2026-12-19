"""E379. Time one fixed compact development panel alongside four audited updates.

Use separate interpreters for evaluation and training. Both schedules have
the same controls, inputs, CPU thread limits, CUDA allocator caps and two
PPO passes. Interrupted work is recoverable but excluded from timing.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import panel_overlap_clock
from panel_pair_proof import verify_training
import queue_catalogue
import queue_duplex
from queue_horizon import SCRIPTS
import queue_native as queue

PAIRS = {'panel-a': (491, ('serial', 'overlap')), 'panel-b': (499, ('overlap', 'serial'))}


def arguments(argv):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('trial', type=Path)
    p.add_argument('directory', type=Path)
    p.add_argument('--panel-pair', required=True)
    for name in ('scratch', 'past', 'exe'):
        p.add_argument('--' + name, type=Path, required=True)
    p.add_argument('--smoke', action='store_true')
    a = p.parse_args(argv)
    root = a.directory
    if (root.parent != Path('.neural') or root.resolve() != Path.cwd()/root or root.name not in PAIRS
            or a.trial.name != 'native_trial.py'
            or any(queue.digest(a.trial.with_name(f)) != sha for f, sha in SCRIPTS.items())):
        raise ValueError('Expected the pinned E367 training inputs')
    a.training_seed, a.order = PAIRS[root.name]
    if a.panel_pair != a.order[0] + '-first':
        raise ValueError('Wrong scheduling order')
    a.control_cache = Path(str(root) + '-controls')
    a.seed, a.deals, a.runtime = root.name, root.name + '-dev', 'bun'
    a.iterations, a.slots, a.games, a.workers = (2, 2, 2, 2) if a.smoke else (4, 384, 144, 12)
    a.parallel = a.games
    return a


def prepare(trial, args, options, base):
    import horizon_inputs
    import numpy
    import torch

    root = args.directory
    root.mkdir(parents=True, exist_ok=True)
    info = dict(args=options, trial=SCRIPTS['native_trial.py'], worker=SCRIPTS['native.py'],
                parent=queue.digest(args.scratch), past=queue.digest(args.past), simulator=queue.digest(args.exe),
                torch=str(torch.__version__), numpy=numpy.__version__,
                device='cpu' if args.smoke else torch.cuda.get_device_name())
    if not any(root.iterdir()):
        queue.receipt(root/'queue.json', info)
    if queue.read(root/'queue.json') != info:
        raise ValueError('Changed panel queue')
    preserve = queue_duplex.preserve
    anchor = preserve(root/'scratch.pt', lambda p: horizon_inputs.transfer(
        args.scratch, p, base, trial.ARMS['v9-pass'], True))
    command = [*trial.sim_command('bun')[:-1], trial.SCRIPT.with_name('policy_probe.ts'), '--seed', args.seed,
               '--rounds', str(args.iterations), '--shards', '1', '--shard', '0']
    raw, specs = trial.registration_rounds(subprocess.check_output(command), args, base['cardIds'])
    if any(spec['games'] != (2 if args.smoke else 432) for spec in specs):
        raise ValueError('Unexpected game count')
    workload = preserve(root/'workload.json', lambda p: p.write_bytes(raw))
    study = dict(parent=info['parent'], initial=anchor, workload=workload, seed=args.training_seed,
                 profile='v9-pass', teacher_free=True, order=list(args.order))
    preserve(root/'experiment.json', lambda p: p.write_bytes(json.dumps(study).encode()))
    return specs


def panel_input(args, name):
    if name == 'full':
        return args.scratch, 'full'
    root = args.directory
    if name == 'after':
        return root/'serial'/f'{args.iterations-1:04d}.pt', 'v9-pass'
    return root/'scratch.pt', 'v9-pass'


def child(args, kind, name):
    import torch

    root = args.directory
    if not args.smoke:
        torch.cuda.set_per_process_memory_fraction(.78 if kind == 'train' else .15)
    if kind == 'train':
        cmd = queue_duplex.command(root, 0, args.training_seed, args.exe, args.smoke)
        cmd[:2] = [str(root/'workload.json'), str(root/name)]
        queue_catalogue.worker(args.trial.with_name('native.py'), cmd, time.monotonic())
    else:
        import profile_trial as profile
        torch.set_num_threads(2)
        start = time.monotonic()
        profile.evaluate_candidate(args, name, *panel_input(args, name))
        queue.receipt(root/name/'timer.json', dict(seconds=time.monotonic()-start))


def schedule(args, argv, mode):
    """Measure launch through process exit, waiting for both children on errors."""
    logs = args.directory/'logs'
    logs.mkdir(exist_ok=True)
    run = dict(mode=mode, unix_start=time.time(), start=time.monotonic())
    processes, paths = {}, {}
    try:
        for kind in ('panel', 'train'):
            if kind == 'train' and mode in ('full', 'after'):
                break
            name = mode if kind == 'train' or mode in ('full', 'after') else mode+'-direct'
            cmd = [sys.executable, '-B', '-u', __file__, '--'+kind, name, *argv]
            run[kind] = [time.monotonic()]
            paths[kind] = (args.directory if kind == 'train' else logs)/(name+'.log')
            with paths[kind].open('wb') as log:
                processes[kind] = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT,
                                                   creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
            if mode == 'serial' and kind == 'panel':
                if processes[kind].wait():
                    break
                run[kind].append(time.monotonic())
        pending = {k for k in processes if len(run[k]) == 1}
        while pending:
            for k in tuple(pending):
                if processes[k].poll() is not None:
                    run[k].append(time.monotonic())
                    pending.remove(k)
            if pending:
                time.sleep(.02)
    finally:
        for process in processes.values():
            process.wait()
    run.update(end=time.monotonic(), unix_end=time.time())
    for kind, process in processes.items():
        if process.returncode:
            print(paths[kind].read_bytes()[-2048:].decode(errors='replace'), flush=True)
            raise RuntimeError(f'{mode} {kind} exited {process.returncode}')
    panel = mode if mode in ('full', 'after') else mode + '-direct'
    run['panel_seconds'] = queue.read(args.directory/panel/'timer.json')['seconds']
    print(json.dumps(run), flush=True)
    return run


def read_panel(args, name):
    """Require every candidate game, including Past, and wholly warm timed controls."""
    import profile_trial as profile

    path = args.directory/name
    rows = []
    hits = 0
    for opponent in profile.FINAL:
        expected = args.games * (1 if opponent == 'hard' else 2)
        records = [json.loads(line) for line in (path/(opponent+'.log')).read_bytes().splitlines()]
        receipt, = [r for r in records if 'control_cache_hits' in r]
        n = receipt['control_cache_hits']
        if (receipt['challenger_games'] != 2*args.games or receipt['control_games'] != expected
                or n not in (0, expected) or (name != 'full' and n != expected)
                or [r['arena']['games'] for r in records if 'arena' in r]
                != ([] if n else [expected]) + [2*args.games]):
            raise ValueError('Unmatched candidate or control population')
        hits += n
        rows.extend(profile.read_rows([path/(opponent+'.jsonl')]))
    checkpoint, arm = panel_input(args, name)
    checked = profile.checked(rows, args.games, arm, queue.digest(checkpoint))
    if checked[0]['past'] != queue.digest(args.past):
        raise ValueError('Wrong frozen rival')
    return checked, rows, hits


def compare(trial, args, argv):
    root = args.directory
    trial.torch.set_num_threads(2)
    base = trial.schema(2, 'bun')
    specs = prepare(trial, args, argv[1:], base)
    resumed = any(root.glob('*/*.ready.json'))
    # Only the full reference populates the cache. The two direct panels
    # always play all of their own challenger games in separate processes.
    full_time = schedule(args, argv, 'full')
    full, _, cold_hits = read_panel(args, 'full')
    runs = [schedule(args, argv, mode) for mode in args.order]
    perf = verify_training(trial, root, specs, base, runs)
    direct, rows, hits = read_panel(args, 'serial-direct')
    _, repeated, other_hits = read_panel(args, 'overlap-direct')
    if rows != repeated or hits != other_hits:
        raise ValueError('The fixed reference changed under overlap')
    if not resumed and any(stats['timing_segments'] != 1 for stats in perf.values()):
        raise ValueError('Interrupted training clock')
    clock = None if resumed else panel_overlap_clock.measure(runs, args.order, smoke=args.smoke)
    endpoint_time = schedule(args, argv, 'after')
    endpoint, _, endpoint_hits = read_panel(args, 'after')
    changes = {name: list(trial.contrast(prior, endpoint)) for name, prior in [('full', full), ('direct', direct)]}
    result = dict(clock=clock, runs=runs, resumed=resumed, performance=perf, full=full_time,
                  after=endpoint_time, changes=changes, hits=[cold_hits, hits, other_hits, endpoint_hits])
    queue.receipt(root/'study.json', result)
    print(json.dumps(result, allow_nan=False), flush=True)


def main(argv):
    part = argv[:2] if argv[0] in ('--train', '--panel') else []
    argv = argv[len(part):]
    args = arguments(argv)
    os.environ['TRACE7_POLICY_THREADS'] = '2' if args.smoke else '6'
    sys.path.insert(0, str(args.trial.resolve().parent))
    if part:
        child(args, part[0][2:], part[1])
    else:
        import native_trial
        compare(native_trial, args, argv)


if __name__ == '__main__':
    main(sys.argv[1:])
