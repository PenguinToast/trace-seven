"""Replay a frozen PPO batch with dynamic shapes, padding and CUDA graphs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import random
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from inference import RolloutGraphs, bucket, buffers, populate
from model import load, schema
from train import arguments, arena_config, rollout_jobs
from workers import WorkerPool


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


def run(options):
    os.environ['CUBLAS_WORKSPACE_CONFIG'] = ':4096:8'
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(2)
    torch.set_float32_matmul_precision('high')
    args = arguments(['ppo', '--games', str(options.games), '--deals', options.deals, '--matched',
                      '--pool', 'varied', '--profile', '--workers', str(options.workers),
                      '--parallel', str(options.parallel), '--headless', '--binary', '--opponent', 'league',
                      '--selective', '--bf16', '--deterministic', '--runtime', options.runtime,
                      '--output', 'unused'])
    torch.manual_seed(args.seed)
    config = arena_config(args)
    spec = schema(2, args.runtime)
    nets = {k: load(path, spec, 'cuda')[0] for k, path in [('net', options.checkpoint), ('past', options.past)]}
    modes = dict(dynamic=None, padded={k: Padded(n, True) for k, n in nets.items()},
                 graph={k: RolloutGraphs(n, True) for k, n in nets.items()})
    jobs = rollout_jobs(args, 0, random.Random(args.seed))
    reference = {}
    with WorkerPool() as pool:
        for mode in ['graph', 'padded', 'dynamic', 'graph', 'graph', 'dynamic']:
            print(json.dumps(dict(mode=mode)), flush=True)
            results, seqs = play(config, jobs, nets, True, record=True, pool=pool, graphs=modes[mode])
            if not all(result.get('winner') for result in results):
                raise RuntimeError('Incomplete benchmark games')
            digest = hashlib.sha256(json.dumps(results, sort_keys=True).encode())
            for seq in seqs:
                for row, logp, value, hidden in seq:
                    digest.update(row)
                    digest.update(np.asarray([logp, value]))
                    digest.update(hidden)
            # Numerical behavior can differ across tensor shapes. Demand
            # exact agreement for every repeat of a given shape schedule.
            key = 'dynamic' if mode == 'dynamic' else 'padded'
            print(json.dumps(dict(mode=mode, digest=digest.hexdigest(),
                                  allocated_MiB=torch.cuda.memory_allocated() // 2**20)), flush=True)
            if reference.setdefault(key, digest.digest()) != digest.digest():
                raise RuntimeError(f'Rollout diverged under {mode}')


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--checkpoint', required=True, type=Path)
    p.add_argument('--past', required=True, type=Path)
    p.add_argument('--deals', default='graphs-a')
    p.add_argument('--runtime', default='bun')
    p.add_argument('--games', type=positive, default=128)
    p.add_argument('--parallel', type=positive, default=128)
    p.add_argument('--workers', type=positive, default=5)
    run(p.parse_args())
