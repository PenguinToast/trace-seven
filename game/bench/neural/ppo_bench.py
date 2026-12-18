"""Paired PPO throughput from one on-policy rollout. Never write training weights."""
import argparse
from copy import deepcopy
from contextlib import contextmanager, nullcontext
import hashlib
import json
import os
from pathlib import Path
import random
from statistics import median
import sys
from tempfile import TemporaryDirectory
import time

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from inference import RolloutGraphs
from learning import Sequence, credit, epoch
from model import load, schema
from resident import Resident
from rollout_bench import checkpoint_hash, fingerprint
from train import arena_config, arguments, rollout_jobs


def state_digest(model, optimizer):
    digest = hashlib.sha256()
    def visit(x):
        if torch.is_tensor(x):
            digest.update(str((x.dtype, tuple(x.size()))).encode())
            digest.update(x.detach().cpu().contiguous().numpy().tobytes())
        elif isinstance(x, dict):
            for k, v in sorted(x.items()):
                visit(k)
                visit(v)
        elif isinstance(x, (list, tuple)):
            for value in x:
                visit(value)
        else:
            digest.update(repr(x).encode() + b'\0')
    visit(model.state_dict())
    visit(optimizer.state_dict())
    return digest.hexdigest()


def operator_times(averages):
    """Keep CPU attribution and physical device events in separate rankings.

    The CUDA time on an aten row can describe the same work as a kernel
    row. Neither sum estimates elapsed time when streams overlap.
    """
    ops = [op for op in averages if not op.key.startswith('ProfilerStep')]

    def ranked(kind, attribute):
        times = [(getattr(op, attribute), op.key, op.count) for op in ops
                 if op.device_type == kind and getattr(op, attribute) > 0]
        return dict(total_ms=round(sum(t for t, _, _ in times) / 1000, 2),
                    operators=[dict(name=name, calls=n, self_ms=round(t / 1000, 3))
                               for t, name, n in sorted(times, reverse=True)[:15]])

    kind = torch.autograd.DeviceType
    return dict(cpu=ranked(kind.CPU, 'self_cpu_time_total'),
                device=ranked(kind.CPU, 'self_device_time_total'),
                cuda_events=ranked(kind.CUDA, 'self_device_time_total'))


@contextmanager
def profile_steps(optimizer, device, count):
    """Trace a separate trial. Keep expensive tracing out of throughput numbers."""
    completed = 0
    reports = []
    def report(trace):
        result = operator_times(trace.key_averages())
        if device.type == 'cuda':
            from timeline import summarize
            with TemporaryDirectory() as folder:
                path = Path(folder) / 'ppo.json'
                trace.export_chrome_trace(str(path))
                result['timeline'] = summarize(json.loads(path.read_bytes()))
        reports.append(result)
    activities = [torch.profiler.ProfilerActivity.CPU]
    if device.type == 'cuda':
        activities.append(torch.profiler.ProfilerActivity.CUDA)
    schedule = torch.profiler.schedule(wait=2, warmup=1, active=count, repeat=1)
    with torch.profiler.profile(activities=activities, schedule=schedule, on_trace_ready=report) as trace:
        def step(*_):
            nonlocal completed
            completed += 1
            trace.step()
        with optimizer.register_step_post_hook(step):
            yield reports
    if completed < count + 3 or len(reports) != 1:
        raise RuntimeError('Need three warmup updates plus the requested profiling batches')


def trial(net, checkpoint, sequences, args, staged, device, profile=0):
    model = deepcopy(net)
    model.history.flatten_parameters()
    opt = torch.optim.AdamW(model.parameters(), lr=args.lr, fused=device.type == 'cuda')
    opt.load_state_dict(deepcopy(checkpoint['optimizer']))
    for group in opt.param_groups:
        group['lr'] = args.lr
    order = random.Random(args.seed)
    def clock():
        if device.type == 'cuda':
            torch.cuda.synchronize()
        return time.perf_counter()
    if device.type == 'cuda':
        torch.cuda.reset_peak_memory_stats()
    t0 = clock()
    cache = Resident(sequences, model.spec, args.length, device) if staged else None
    prep = clock()-t0
    metrics, times = [], []
    timing = profile_steps(opt, device, profile) if profile else nullcontext()
    with timing as reports:
        for _ in range(args.epochs):
            before = clock()
            metrics.append(epoch(model, opt, sequences, args, order, rl=True, resident=cache))
            times.append(clock()-before)
    elapsed = clock()-t0
    return dict(batch=args.batch, resident=staged, seconds=elapsed, prep_s=prep, epochs_s=times,
                metrics=metrics, choices_per_second=metrics[0]['choices']/elapsed,
                peak_mib=(torch.cuda.max_memory_allocated()//2**20 if device.type == 'cuda' else None),
                state_sha256=state_digest(model, opt), **(dict(profile=reports[0]) if reports else {}))


def run(options):
    os.environ['CUBLAS_WORKSPACE_CONFIG'] = ':4096:8'
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(2)
    torch.set_float32_matmul_precision('high')
    device = torch.device(options.device)
    flags = ['--bf16'] if device.type == 'cuda' else []
    if options.registration_prefix:
        flags.append('--registration-prefix')
    args = arguments(['ppo', '--games', str(options.games), '--deals', options.deals, '--matched',
                      '--device', options.device,
                      '--workers', str(options.workers), '--parallel', str(options.parallel),
                      '--pool', 'varied', '--headless', '--binary', '--opponent', 'league',
                      '--beliefs', '--ordinary-beliefs', '--curriculum', '.1', '--selective',
                      '--bucket', '--profile', '--entropy', '.003', '--kl-penalty', '.2', '--lr', '.00006',
                      '--deterministic', '--runtime', options.runtime, '--output', 'unused', *flags])
    torch.manual_seed(args.seed)
    spec = schema(2, options.runtime)
    net, checkpoint = load(options.checkpoint, spec, device)
    past, prior = load(options.past, spec, device)
    if (len(checkpoint['optimizer']['param_groups']) != 1 or
            type(checkpoint['metadata'].get('teacher_free')) is not bool or
            checkpoint['metadata']['teacher_free'] != prior['metadata'].get('teacher_free')):
        raise ValueError('Use same-lane checkpoints with a single optimizer group')
    networks = dict(net=net, past=past)
    jobs = rollout_jobs(args, 0, random.Random(args.seed))
    graphs = {k: RolloutGraphs(n, True) for k, n in networks.items()} if args.bf16 else None
    results, seqs = play(arena_config(args), jobs, networks, True, record=True, graphs=graphs)
    if not all(result.get('winner') for result in results):
        raise RuntimeError('Incomplete rollout')
    sequences = [Sequence([r[0] for r in t], int(t[-1][0][3]), [r[1:] for r in t]) for t in seqs]
    for seq in sequences:
        credit(seq, .8, .95)
    print(json.dumps(dict(checkpoint=checkpoint_hash(options.checkpoint), past=checkpoint_hash(options.past),
                          registration_prefix=options.registration_prefix,
                          rollout=fingerprint(results, seqs))), flush=True)
    summaries = []
    for size in options.batches:
        args.batch = size
        expected = None
        warm = {False: [], True: []}
        for i, staged in enumerate((False, True, True, False, False, True)):
            sample = trial(net, checkpoint, sequences, args, staged, device)
            print(json.dumps(dict(cold=i<2, **sample)), flush=True)
            key = sample['state_sha256'], sample['metrics']
            if expected is not None and expected != key:
                raise RuntimeError('PPO parameters, optimizer or training metrics changed')
            expected = key
            if i >= 2:
                warm[staged].append(sample)
        if options.profile_batches:
            traced = trial(net, checkpoint, sequences, args, True, device, options.profile_batches)
            if expected != (traced['state_sha256'], traced['metrics']):
                raise RuntimeError('Tracing changed the training result')
            print(json.dumps(dict(batch=size, profiled=options.profile_batches, **traced['profile'])), flush=True)
        for staged in warm:
            runs = warm[staged]
            summaries.append(dict(batch=size, resident=staged, seconds=median(r['seconds'] for r in runs),
                                  choices_per_second=median(r['choices_per_second'] for r in runs),
                                  peak_mib=runs[0]['peak_mib']))
    print(json.dumps(dict(verified=summaries)), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--checkpoint', required=True, type=Path)
    p.add_argument('--past', required=True, type=Path)
    p.add_argument('--device', choices=['cuda','cpu'], default='cuda')
    p.add_argument('--runtime', default='node')
    p.add_argument('--registration-prefix', action='store_true',
                   help='Send both open deck lists once per game in the full v2 binary rollout')
    p.add_argument('--deals', default='ppo-throughput-a')
    p.add_argument('--games', type=positive, default=256)
    p.add_argument('--parallel', type=positive, default=256)
    p.add_argument('--workers', type=positive, default=8)
    p.add_argument('--batches', type=positive, nargs='+', default=[1024, 2048])
    p.add_argument('--profile-batches', type=positive,
                   help='Report CPU and device operator times on extra verified resident updates')
    run(p.parse_args())
