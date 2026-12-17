"""Paired PPO throughput from one on-policy rollout. Never write training weights."""
import argparse
from copy import deepcopy
import hashlib
import json
import os
from pathlib import Path
import random
from statistics import median
import sys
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


def trial(net, checkpoint, sequences, args, staged, device):
    model = deepcopy(net)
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
    for _ in range(args.epochs):
        before = clock()
        metrics.append(epoch(model, opt, sequences, args, order, rl=True, resident=cache))
        times.append(clock()-before)
    elapsed = clock()-t0
    return dict(batch=args.batch, resident=staged, seconds=elapsed, prep_s=prep, epochs_s=times,
                metrics=metrics, choices_per_second=metrics[0]['choices']/elapsed,
                peak_mib=(torch.cuda.max_memory_allocated()//2**20 if device.type == 'cuda' else None),
                state_sha256=state_digest(model, opt))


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
    run(p.parse_args())
