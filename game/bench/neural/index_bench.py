"""Compare row indexing during recurrent PPO on one freshly audited rollout.

From game/, run e.g. python -B bench/neural/index_bench.py .neural/native-b/scratch
--iteration 2 --device cuda --repeat 2. Each trial starts at the same checkpoint
and AdamW state. The readout stays dense and unused belief targets stay off.
"""
import argparse
from copy import deepcopy
import math
import os
from pathlib import Path
from statistics import median
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from learning import epoch
from model import INDEX_MODES
from pack_bench import capture, emit, trial
from ppo_bench import profile_steps, state_digest
from resident import Resident


def profile(data, batches, expected):
    """Separate from timing. Reject any trace changing the trained result."""
    net, opt, sequences, args = data
    net, opt = deepcopy((net, opt))
    net.history.flatten_parameters()
    cache = Resident(sequences, net.spec, args.length, net.device, beliefs=False)
    rng = np.random.default_rng(args.seed)
    with profile_steps(opt, net.device, batches) as reports:
        metrics = [epoch(net, opt, sequences, args, rng, rl=True, resident=cache)
                   for _ in range(args.epochs)]
    if (state_digest(net, opt), metrics) != expected:
        raise RuntimeError('Profiling changed the training result')
    return reports[0]


def benchmark(opts):
    data = capture(opts)
    net = data[0]
    arms = ['dense', *opts.arms]
    expected, times = {}, {}
    try:
        for i in range(opts.repeat + 1):
            for arm in (arms if i % 2 == 0 else reversed(arms)):
                net.configure_indexing(arm)
                # pack_bench's skip arm uses Resident with beliefs=False,
                # pack_readout=False and a fixed dense FP32 probe at the end.
                report, vectors = trial(*data, 'skip')
                report['arm'] = arm
                key = report['state_sha256'], report['metrics']
                if key != expected.setdefault(arm, key):
                    raise RuntimeError(f'Inconsistent repeated trial for {arm}')
                if not i and arm == 'dense':
                    reference = vectors
                delta = {k: float((a - b).abs().max()) for k, a, b in
                         zip(('parameter', 'optimizer', 'probe'), reference, vectors, strict=True)}
                if not all(map(math.isfinite, delta.values())):
                    raise RuntimeError('Nonfinite state or fixed probe')
                emit(cold=i == 0, exact=key == expected['dense'], max_abs_delta=delta, **report)
                if i:
                    times.setdefault(arm, []).append(report['seconds'])
        elapsed = {k: median(v) for k, v in times.items()}
        exact = {k: v == expected['dense'] for k, v in expected.items()}
        emit(warm_seconds=elapsed, speedup={k: elapsed['dense'] / t for k, t in elapsed.items()},
             exact=exact)
        if opts.profile_batches:
            for arm in arms:
                net.configure_indexing(arm)
                emit(arm=arm, profiled=opts.profile_batches,
                     **profile(data, opts.profile_batches, expected[arm]))
        if opts.require_exact and not all(exact.values()):
            raise RuntimeError('Indexing changed model, optimizer or training metrics')
    finally:
        net.configure_indexing('dense')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('--iteration', type=int, default=0)
    parser.add_argument('--games', type=positive)
    parser.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    parser.add_argument('--exe', type=Path)
    parser.add_argument('--runtime')
    parser.add_argument('--audit-workers', type=positive)
    parser.add_argument('--epochs', type=positive)
    parser.add_argument('--repeat', type=int, default=2, help='Warm repeats after one cold pass')
    parser.add_argument('--arms', nargs='+', choices=INDEX_MODES[1:], default=INDEX_MODES[1:],
                        help='Alternatives to compare against the automatic dense baseline')
    parser.add_argument('--require-exact', action='store_true')
    parser.add_argument('--profile-batches', type=positive, help='Trace extra updates outside timing')
    opts = parser.parse_args()
    if min(opts.repeat, opts.iteration) < 0 or len(set(opts.arms)) != len(opts.arms):
        parser.error('Expected nonnegative repeat and iteration and no duplicate arms')
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    benchmark(opts)
