"""E398. Two independent Scratch duration curves on one gated GPU.

Keep the original duplex subprocess, admission barriers and recovery worker.
Read the development panels only after both terminal checkpoints commit.
"""
import argparse
import json
import os
from pathlib import Path
import sys
import time
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_worker
from panel_pair_proof import _round
from queue_compact_recent import panel
import queue_duplex as driver
from queue_horizon import SCRIPTS
import queue_native as queue

SEEDS = {'curve-a': (541, 547), 'curve-b': (557, 563)}
ROUNDS = 40
SIM = '0007b07809fe047b5f23878a59cadc37772fb794a90b0e39a8478581368d20d9'


def arguments(argv):
    p = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    p.add_argument('trial', type=Path)
    p.add_argument('directory', type=Path)
    p.add_argument('--curve-rounds', required=True, choices=[ROUNDS], type=int)
    for key in ('scratch', 'past', 'exe'):
        p.add_argument('--'+key, type=Path, required=True)
    p.add_argument('--smoke', action='store_true')
    args = p.parse_args(argv)
    root = args.directory
    if (root.parent != Path('.neural') or root.resolve() != Path.cwd()/root or root.name not in SEEDS
            or args.trial.name != 'native_trial.py'
            or any(queue.digest(args.trial.with_name(k)) != v for k, v in SCRIPTS.items())
            or not args.smoke and (args.exe != Path('.neural/progress-e395') or queue.digest(args.exe) != SIM)):
        raise ValueError('Expected E367 learner and E395 simulator in a curve job')
    args.serial = False
    args.control_cache = Path(str(root)+'-controls')
    args.seed, args.deals, args.runtime = root.name, root.name+'-dev', 'bun'
    args.iterations, args.games, args.workers = (2, 2, 2) if args.smoke else (ROUNDS, 144, 12)
    args.parallel = args.games
    return args


def prepare(trial, args, options, base):
    """Bind the additional Past panel input without exposing it to the trainer."""
    import horizon_inputs
    root = args.directory
    past = queue.digest(args.past)

    def read(path):
        info = queue.read(path)
        if path != root/'queue.json' or info.pop('past', None) != past:
            raise ValueError('Changed evaluation opponent')
        return info

    def receipt(path, info):
        if path != root/'queue.json':
            raise ValueError('Unexpected queue receipt')
        queue.receipt(path, dict(info, past=past))

    pin = SimpleNamespace(read=read, receipt=receipt, digest=queue.digest)
    with patch.multiple(driver, ROUNDS=ROUNDS, queue=pin, TRIAL=SCRIPTS['native_trial.py'],
                        WORKER=SCRIPTS['native.py']), patch.object(trial, 'transfer', horizon_inputs.transfer):
        return driver.setup(trial, args, options, base, SEEDS[root.name])


def _plan(commands, smoke):
    """The stock parent only admits four iterations. Require exact E398 commands instead."""
    if len(commands) != 2:
        raise ValueError('Expected two curve lanes')
    root = Path(commands[0][1]).parent
    if (root.parent != Path('.neural') or root.name not in SEEDS or root.resolve() != Path.cwd()/root
            or not (root/'experiment.json').is_file()):
        raise ValueError('Unknown curve experiment')
    options = queue.read(root/'queue.json')['args']
    exe = options[options.index('--exe')+1]
    rounds = 2 if smoke else ROUNDS
    with patch.object(driver, 'ROUNDS', ROUNDS):
        expected = [driver.command(root, i, seed, exe, smoke) for i, seed in enumerate(SEEDS[root.name])]
    if commands != expected or smoke != ('--smoke' in options):
        raise ValueError('Changed curve commands or seeds')
    starts = []
    for cmd in commands:
        folder = Path(cmd[1])
        marks = sorted(folder.glob('*.ready.json'))
        if (folder.is_symlink() or len(marks) > rounds or any(
                m.is_symlink() or m.name != f'{i:04d}.ready.json' for i, m in enumerate(marks))):
            raise ValueError('Invalid curve prefix')
        starts.append(len(marks))
    if starts[0] - starts[1] not in (0, 1):
        raise ValueError('Invalid duplex recovery order')
    return starts, rounds


def evaluate(trial, args, initial):
    root = args.directory
    end, mid = args.iterations, 1 if args.smoke else 16
    lanes = ('lane0', 'lane1')
    times = []

    def run(name, path, sha):
        record = dict(name=name, unix_start=time.time(), start=time.monotonic())
        result = panel(args, name, path, sha, warm=name != 'direct')
        record.update(end=time.monotonic(), unix_end=time.time())
        times.append(record)
        return result

    direct = run('direct', root/'scratch.pt', initial)
    reports, changes = {}, {}
    for n in (end, mid):
        reports[n] = {}
        for lane in lanes:
            stem = root/lane/f'{n-1:04d}'
            sha = queue.read(stem.with_suffix('.ready.json'))['files']['.pt']
            reports[n][lane] = run(f'{lane}-{n}', stem.with_suffix('.pt'), sha)
        changes[str(n)] = {k: list(trial.contrast(direct, reports[n][k])) for k in lanes}
    changes[f'{mid}_to_{end}'] = {k: list(trial.contrast(reports[mid][k], reports[end][k])) for k in lanes}
    return times, changes


def main(argv):
    args = arguments(argv)
    root = args.directory
    os.environ['TRACE7_POLICY_THREADS'] = '2' if args.smoke else '6'
    sys.path.insert(0, str(args.trial.resolve().parent))
    import native_trial as trial

    trial.torch.set_num_threads(2)
    base = trial.schema(2, 'bun')
    commands, rounds, exp = prepare(trial, args, argv[1:], base)
    with patch.object(duplex_worker, '_plan', _plan):
        clock = duplex_worker.run(args.trial.with_name('native.py'), commands, smoke=args.smoke, timeout=4200)
    perf = {}
    for i, (cmd, specs, run) in enumerate(zip(commands, rounds, clock['runs'], strict=True)):
        folder = Path(cmd[1])
        if (queue.digest(root/'scratch.pt') != exp['initial']
                or queue.digest(cmd[0]) != exp['workloads'][f'{root.name}-{i}']):
            raise ValueError('Changed transfer or schedule')
        for j, spec in enumerate(specs):
            _round(folder, j, spec, queue.read(folder/f'{j:04d}.ready.json'))
        perf[folder.name] = driver.summarize(trial, root, specs, base, run)
    panels, changes = evaluate(trial, args, exp['initial'])
    result = dict(performance=perf, clock=clock, resumed=any(r['start_iteration'] for r in clock['runs']),
                  panels=panels, changes=changes)
    queue.receipt(root/'study.json', result)
    print(json.dumps(result, allow_nan=False), flush=True)


if __name__ == '__main__':
    main(sys.argv[1:])
