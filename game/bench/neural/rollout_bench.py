"""Compare dynamic, padded and CUDA graph rollouts, or sweep graph worker and slot counts."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import random
from statistics import median
import subprocess
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from inference import RolloutGraphs, bucket, buffers, populate
from model import load, schema
from train import arguments, arena_config, rollout_jobs
from workers import WorkerPool
from ready import ReadySchedule

SETTINGS = ((6, 192), (8, 384), (10, 512), (12, 768), (16, 1024))


class Padded:
    """Reference with exactly the shapes and inputs used for graph replay."""

    def __init__(self, net, bf16):
        self.net, self.bf16 = net, bf16

    def __call__(self, state, board, actions, hidden):
        n, m = actions.shape[:2]
        inputs = state, board, actions, hidden
        size = bucket(n, board.size(1), m)
        if size is None:
            return self.net(*inputs)
        static = buffers(inputs, size)
        populate(static, inputs)
        logits, values, _, memory = self.net(*static)
        return logits[:n, :m], values[:n], None, memory[:n]


def fingerprint(results, seqs):
    digest = hashlib.sha256(json.dumps(results, sort_keys=True).encode())
    learner_steps = decisions = 0
    for seq in seqs:
        learner_steps += len(seq)
        for row, logp, value, hidden in seq:
            digest.update(row)
            digest.update(np.asarray([logp, value]))
            digest.update(hidden)
            # Only the learner is recorded, and a forced prompt has no
            # alternative for the policy to learn to prefer.
            decisions += int(row[1] > 1)
    return digest.hexdigest(), learner_steps, decisions


def measure(config, jobs, nets, pool, graphs, schedule=None):
    before = {k: (g.replays, g.fallback) for k, g in graphs.items()}
    torch.cuda.synchronize()
    torch.cuda.reset_peak_memory_stats()
    start = perf_counter()
    results, seqs = play(config, jobs, nets, True, record=True, pool=pool, graphs=graphs, schedule=schedule)
    torch.cuda.synchronize()
    seconds = perf_counter() - start
    if len(results) != len(jobs) or not all(result.get('winner') for result in results):
        raise RuntimeError('Incomplete benchmark games')
    steps = sum(g['steps'] for g in results)
    digest, learner_steps, decisions = fingerprint(results, seqs)
    if not decisions:
        raise RuntimeError('No learner decisions in benchmark')
    return dict(seconds=seconds, games=len(results), steps=steps, learner_steps=learner_steps,
                learner_decisions=decisions, games_per_second=len(results) / seconds,
                steps_per_second=steps / seconds, learner_decisions_per_second=decisions / seconds,
                digest=digest, allocated_MiB=torch.cuda.memory_allocated() // 2**20,
                peak_allocated_MiB=torch.cuda.max_memory_allocated() // 2**20,
                peak_reserved_MiB=torch.cuda.max_memory_reserved() // 2**20,
                graphs={k: dict(sizes=sorted(g.entries), oom=sorted(g.oom),
                                replays=g.replays-before[k][0], fallback=g.fallback-before[k][1])
                        for k, g in graphs.items()})


def checkpoint_hash(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def ready_runs(options, config, jobs, nets):
    """Separate timing-sensitive scheduling from deterministic replay.

    Compare each live dispatch with a blocking replay of exactly those
    worker sets. Baseline passes bracket the live runs. All learner weights
    stay frozen, and every batch consumes all selected worker replies.
    """
    graphs = {k: RolloutGraphs(n, True) for k, n in nets.items()}
    experiment = dict(workers=options.workers, slots=options.parallel, seed=options.deals,
                      games=len(jobs), checkpoint=checkpoint_hash(options.checkpoint),
                      past=checkpoint_hash(options.past))
    with options.ready.open('x', encoding='utf8') as archive, WorkerPool() as pool:
        def trial(name, plan=None):
            row = measure(config, jobs, nets, pool, graphs, plan)
            print(json.dumps(dict(trial=name, **row)), flush=True)
            return row['digest']

        print(json.dumps(experiment), file=archive, flush=True)
        baseline = trial('cold')
        if trial('barrier-before') != baseline:
            raise RuntimeError('Barrier repeat diverged')
        for ms in options.delays:
            live = ReadySchedule(options.workers, ms)
            digest = trial(f'live-{ms}', live)
            print(json.dumps(dict(delay_ms=ms, batches=live.batches, digest=digest)),
                  file=archive, flush=True)
            replay = ReadySchedule(options.workers, ms, live.batches)
            if trial(f'replay-{ms}', replay) != digest:
                raise RuntimeError('Replayed dispatch produced different trajectories')
        if trial('barrier-after') != baseline:
            raise RuntimeError('Barrier repeat diverged after ready scheduling')


def graph_runs(options, config, jobs, nets):
    graphs = {k: RolloutGraphs(n, True) for k, n in nets.items()}
    setting = dict(workers=options.workers, parallel=options.parallel)
    schedule = hashlib.sha256(json.dumps([options.deals, jobs], sort_keys=True).encode()).hexdigest()
    runs = []
    with WorkerPool() as pool:
        for index in range(3):
            label = dict(mode='graph', trial='cold' if index == 0 else f'warm-{index}', **setting)
            print(json.dumps(label), flush=True)
            # No trajectory tensors from the previous pass survive into this
            # measurement. Worker processes and graph captures stay warm.
            row = measure(config, jobs, nets, pool, graphs)
            print(json.dumps(dict(**label, **row)), flush=True)
            if runs and (row['digest'], row['graphs']) != (runs[0]['digest'], runs[0]['graphs']):
                raise RuntimeError(f'Rollout or graph usage diverged under {setting}')
            runs.append(row)
    warm = runs[1:]
    return dict(**setting, games=len(jobs), schedule=schedule,
                checkpoint=checkpoint_hash(options.checkpoint), past=checkpoint_hash(options.past),
                digest=runs[0]['digest'], cold_seconds=runs[0]['seconds'],
                warm_seconds=median(r['seconds'] for r in warm),
                warm_games_per_second=median(r['games_per_second'] for r in warm),
                warm_learner_decisions_per_second=median(r['learner_decisions_per_second'] for r in warm),
                peak_allocated_MiB=max(r['peak_allocated_MiB'] for r in runs),
                peak_reserved_MiB=max(r['peak_reserved_MiB'] for r in runs),
                fallbacks=sum(g['fallback'] for g in runs[0]['graphs'].values()))


def sweep(options):
    # Isolate CUDA allocator state, model caches and simulator processes.
    # No timing from the separate dynamic/padded control bench is included.
    settings = []
    for workers, parallel in SETTINGS:
        command = [sys.executable, '-B', '-u', str(Path(__file__).resolve()), '--graph-only',
                   '--checkpoint', str(options.checkpoint), '--past', str(options.past),
                   '--runtime', options.runtime, '--deals', options.deals, '--games', str(options.games),
                   '--workers', str(workers), '--parallel', str(parallel)]
        if options.registration_prefix:
            command.append('--registration-prefix')
        summary = None
        with subprocess.Popen(command, stdout=subprocess.PIPE, text=True) as child:
            for line in child.stdout:
                print(line, end='', flush=True)
                record = json.loads(line)
                if 'setting' in record:
                    summary = record['setting']
            if child.wait():
                raise subprocess.CalledProcessError(child.returncode, command)
        if (not summary or (summary['workers'], summary['parallel']) != (workers, parallel)
                or summary['games'] != options.games):
            raise RuntimeError('Missing graph setting result')
        if settings and any(summary[k] != settings[0][k] for k in ('games', 'schedule', 'checkpoint', 'past')):
            raise RuntimeError('Different workloads across sweep settings')
        settings.append(summary)
    print(json.dumps(dict(sweep=sorted(settings, key=lambda x: -x['warm_learner_decisions_per_second']))),
          flush=True)


def run(options):
    if options.sweep:
        return sweep(options)
    os.environ['CUBLAS_WORKSPACE_CONFIG'] = ':4096:8'
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(2)
    torch.set_float32_matmul_precision('high')
    args = arguments(['ppo', '--games', str(options.games), '--deals', options.deals, '--matched',
                      '--pool', 'varied', '--profile', '--workers', str(options.workers),
                      '--parallel', str(options.parallel), '--headless', '--binary', '--opponent', 'league',
                      '--selective', '--bf16', '--deterministic', '--runtime', options.runtime,
                      '--output', 'unused'] + (['--registration-prefix'] if options.registration_prefix else []))
    torch.manual_seed(args.seed)
    config = arena_config(args)
    spec = schema(2, args.runtime)
    if options.graph_only:
        frozen = checkpoint_hash(options.checkpoint), checkpoint_hash(options.past)
    nets = {k: load(path, spec, 'cuda')[0] for k, path in [('net', options.checkpoint), ('past', options.past)]}
    jobs = rollout_jobs(args, 0, random.Random(args.seed))
    if options.ready:
        return ready_runs(options, config, jobs, nets)
    if options.graph_only:
        result = graph_runs(options, config, jobs, nets)
        if frozen != (result['checkpoint'], result['past']):
            raise RuntimeError('Checkpoint changed during benchmark')
        print(json.dumps(dict(setting=result)), flush=True)
        return
    modes = dict(dynamic=None, padded={k: Padded(n, True) for k, n in nets.items()},
                 graph={k: RolloutGraphs(n, True) for k, n in nets.items()})
    reference = {}
    with WorkerPool() as pool:
        for mode in ['graph', 'padded', 'dynamic', 'graph', 'graph', 'dynamic']:
            print(json.dumps(dict(mode=mode)), flush=True)
            results, seqs = play(config, jobs, nets, True, record=True, pool=pool, graphs=modes[mode])
            if not all(result.get('winner') for result in results):
                raise RuntimeError('Incomplete benchmark games')
            digest, _, _ = fingerprint(results, seqs)
            # Numerical behavior can differ across tensor shapes. Demand
            # exact agreement for every repeat of a given shape schedule.
            key = 'dynamic' if mode == 'dynamic' else 'padded'
            print(json.dumps(dict(mode=mode, digest=digest,
                                  allocated_MiB=torch.cuda.memory_allocated() // 2**20)), flush=True)
            if reference.setdefault(key, digest) != digest:
                raise RuntimeError(f'Rollout diverged under {mode}')


def parse_args(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--checkpoint', required=True, type=Path)
    p.add_argument('--past', required=True, type=Path)
    p.add_argument('--deals', default='graphs-a')
    p.add_argument('--runtime', default='bun')
    p.add_argument('--registration-prefix', action='store_true', help='send each job’s registration once')
    p.add_argument('--games', type=positive, help='default 128, or 1024 for --sweep')
    p.add_argument('--parallel', type=positive)
    p.add_argument('--workers', type=positive)
    group = p.add_mutually_exclusive_group()
    group.add_argument('--sweep', action='store_true',
                       help='compare five isolated graph settings on the same deals, one cold and two warm runs each')
    group.add_argument('--graph-only', action='store_true', help=argparse.SUPPRESS)
    group.add_argument('--ready', type=Path, help='benchmark and write the worker dispatch log to a new file')
    p.add_argument('--delays', nargs='+', type=float, default=[0., 1.],
                   help='maximum extra milliseconds from first available reply to dispatch')
    args = p.parse_args(argv)
    args.games = args.games or (1024 if args.sweep else 128)
    if args.sweep and (args.parallel or args.workers or args.games < max(n for _, n in SETTINGS)):
        p.error('--sweep sets workers and parallel and requires at least 1024 games')
    args.parallel = args.parallel or 128
    args.workers = args.workers or 5
    if args.ready and (min(args.workers, args.parallel, args.games) < 2
                       or any(not np.isfinite(d) or d < 0 for d in args.delays)):
        p.error('--ready requires multiple workers, slots and games, and finite nonnegative waits')
    return args


if __name__ == '__main__':
    run(parse_args())
