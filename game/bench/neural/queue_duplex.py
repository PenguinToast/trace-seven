"""Two independently resumable compact Scratch trajectories on one GPU (E348)."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_native as queue

SEEDS = {'duplex-a': (457, 461), 'duplex-b': (463, 467)}
TRIAL = '8ad3b7981b145aebd22aae192a1b5f5e6cb245c454eadfba0379c8fe97cca6c1'
WORKER = 'd4f86470b0cea2c8cb2af6436d916d5a374d712253f15361e20293ce75606f99'
ROUNDS = 4


def command(root, slot, seed, exe, smoke):
    lane = 'lane'+str(slot)
    argv = [root/(lane+'-workload.json'), root/lane, '--checkpoint', root/'scratch.pt',
            '--runtime', 'bun', '--exe', exe, '--captions', '--forced-passes', '--stream-audit',
            '--repair-mismatches', '--audit-workers', 2 if smoke else 12, '--parallel', 2 if smoke else 384,
            '--iterations', 2 if smoke else ROUNDS, '--lr', 3e-6, '--kl-penalty', .2, '--entropy', .003,
            '--length', 16, '--batch', 1024, '--seed', seed, '--epochs', 2, '--resident',
            '--device', 'cpu' if smoke else 'cuda', '--persistent-audit', '--overlap-credit',
            '--catalogue-padding', '--defer-hashes', '--packed-rollout', '--current-links']
    if not smoke:
        argv.extend(['--bf16', '--cuda-graphs', '--compact-graphs'])
    return [*map(str, argv), '--ppo-no-prefill']


def preserve(path, write):
    """Never silently change the inputs under a restored marker."""
    temp = path.with_suffix('.partial')
    write(temp)
    if path.exists():
        if queue.digest(temp) != queue.digest(path):
            raise ValueError('Changed duplex input ' + path.name)
        temp.unlink()
    else:
        temp.replace(path)
    return queue.digest(path)


def setup(trial, args, options, base, seeds):
    import numpy
    import torch

    root = args.directory
    root.mkdir(parents=True, exist_ok=True)
    queue_info = dict(args=options, trial=TRIAL, worker=WORKER, parent=queue.digest(args.scratch),
                      simulator=queue.digest(args.exe), torch=str(torch.__version__), numpy=numpy.__version__,
                      device='cpu' if args.smoke else torch.cuda.get_device_name())
    if not any(root.iterdir()):
        queue.receipt(root/'queue.json', queue_info)
    if queue.read(root/'queue.json') != queue_info:
        raise ValueError('Changed duplex queue')
    initial = root/'scratch.pt'
    anchor = preserve(initial, lambda tmp: trial.transfer(args.scratch, tmp, base, trial.ARMS['v9-pass'], True))
    workloads, commands, rounds = {}, [], []
    for slot, seed in enumerate(seeds):
        label = f'{root.name}-{slot}'
        cfg = SimpleNamespace(iterations=2 if args.smoke else ROUNDS, seed=label,
                              deals=label+'-dev', slots=2 if args.smoke else 384, smoke=args.smoke)
        request = [*trial.sim_command('bun')[:-1], trial.SCRIPT.with_name('policy_probe.ts'), '--seed', label,
                   '--rounds', str(cfg.iterations), '--shards', '1', '--shard', '0']
        raw, specs = trial.registration_rounds(subprocess.check_output(request), cfg, base['cardIds'])
        if any(spec['games'] != (2 if args.smoke else 432) for spec in specs):
            raise ValueError('Unexpected duplex registration count')
        argv = command(root, slot, seed, args.exe, args.smoke)
        workloads[label] = preserve(Path(argv[0]), lambda tmp: tmp.write_bytes(raw))
        commands.append(argv)
        rounds.append(specs)
    experiment = dict(parent=queue_info['parent'], initial=anchor, workloads=workloads, seeds=list(seeds),
                      profile='v9-pass', teacher_free=True, simultaneous=not args.serial)
    preserve(root/'experiment.json', lambda tmp: tmp.write_bytes(json.dumps(experiment).encode()))
    return commands, rounds, experiment


def summarize(trial, root, specs, base, run):
    lane = 'lane'+str(run['slot'])
    folder = root/lane
    n = len(specs)
    commits = [queue.read(folder/f'{i:04d}.ready.json') for i in range(n)]
    # Per-child time includes gate waits. Use the joint clock for GPU throughput.
    elapsed = commits[-1]['wall_s']
    perf = trial.summary(folder, specs, 'scratch', elapsed, run_history=True, access_links=True, current_links=True)
    perf['timing_segments'] = len({m['segment'] for m in commits})
    checkpoint = folder/f'{n-1:04d}.pt'
    if queue.digest(checkpoint) != commits[-1]['files']['.pt']:
        raise ValueError('Uncommitted duplex endpoint')
    _, state = trial.load(checkpoint, dict(base, profile=trial.ARMS['v9-pass']), 'cpu')
    saved = queue.read(folder/'args.json')
    meta = state['metadata']
    if (meta['teacher_free'] is not True or meta['games'] != perf['games']
            or saved['checkpoint_sha256'] != queue.digest(root/'scratch.pt')
            or saved['workload_sha256'] != queue.digest(root/(lane+'-workload.json'))):
        raise ValueError('Changed lane ancestry, deals or game count')
    trial.check_conversion(folder, saved, meta, n, None)
    perf['epoch2'] = trial.rate_diagnostics(folder, saved, state, 3e-6, n)
    return perf


def main(argv):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('trial', type=Path)
    p.add_argument('directory', type=Path)
    p.add_argument('--duplex', action='store_true', required=True)
    p.add_argument('--scratch', type=Path, required=True)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--smoke', action='store_true')
    p.add_argument('--serial', action='store_true')
    args = p.parse_args(argv)
    root, script = args.directory, args.trial.with_name('native.py')
    if (args.trial.name != 'native_trial.py' or queue.digest(args.trial) != TRIAL
            or queue.digest(script) != WORKER or root.name not in SEEDS or (args.serial and not args.smoke)
            or root.parent != Path('.neural') or root.resolve() != Path.cwd()/root):
        raise ValueError('Expected a pinned duplex trial')
    os.environ['TRACE7_POLICY_THREADS'] = '2' if args.smoke else '6'
    import duplex_worker
    sys.path.insert(0, str(script.resolve().parent))
    import native_trial as trial

    trial.torch.set_num_threads(2)
    base = trial.schema(2, 'bun')
    commands, rounds, experiment = setup(trial, args, argv[1:], base, SEEDS[root.name])
    clock = duplex_worker.run(script, commands, smoke=args.smoke, serial=args.serial)
    perf = {f'lane{i}': summarize(trial, root, specs, base, run)
            for i, (specs, run) in enumerate(zip(rounds, clock['runs'], strict=True))}
    if (queue.digest(root/'scratch.pt') != experiment['initial']
            or any(queue.digest(cmd[0]) != experiment['workloads'][f'{root.name}-{i}']
                   for i, cmd in enumerate(commands))):
        raise ValueError('Duplex inputs changed during training')
    result = dict(performance=perf, clock=clock)
    queue.receipt(root/'study.json', result)
    print(json.dumps(result, allow_nan=False), flush=True)


if __name__ == '__main__':
    main(sys.argv[1:])
