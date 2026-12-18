"""Measure preparing an ordinary dense Resident from *already credited* seats.

From game/ run
  python -B bench/neural/stage_bench.py .neural/native-c2/scratch --games 32 --exe .neural/progress-e136.exe

Default replays the audited choices with synthetic behavior via host_bench.
Use --fresh --runtime bun --audit-workers 2 for a real policy and referee
capture. Optional --check-ppo also compares two disposable passes on that
capture. Neither mode writes a model. Timings exclude replay, credit, the
rollout digests and verification. Both arms build a complete CPU cache first,
then optionally upload its tensors synchronously. This isolates copy cost
but does not measure overlap or peak memory of the live training process.
"""
import argparse
import hashlib
import os
from pathlib import Path
from statistics import median
import sys
from time import perf_counter
from types import SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import host_bench
import pack_bench
import resident
from collect import positive
from pack_bench import emit


class _AlreadyHashed:
    # PackedHost normally includes a rollout digest in its construction.
    # native._prepare_credit has already computed that for both arms.
    @staticmethod
    def update(row):
        pass


class SeatResident(host_bench.PackedHost):
    """Reuse the seat-wise CPU scatter and inherit the ordinary device gather."""
    def __init__(self, sequences, spec, length, device, *, beliefs=False, pack_readout=False,
                 share_registration=False, share_board=False, bound_links=False):
        if (spec['version'] != 2 or beliefs or pack_readout or share_registration
                or share_board or bound_links):
            raise ValueError('Expected ordinary dense v2 PPO without labels')
        super().__init__(sequences, spec, length, _AlreadyHashed)
        self.share_board = self.bound_links = False
        self.board_rows_projected = self.packed_action_rows = self.dense_action_slots = 0
        upload(self, torch.device(device))


def upload(cache, device):
    if device == cache.device:
        return
    for name, value in vars(cache).items():
        if torch.is_tensor(value):
            setattr(cache, name, value.to(device))
    cache.device = device


def fingerprint(cache):
    """Bind block order to seat ordinals, without process-local object IDs."""
    order = {id(s): i for i, s in enumerate(cache.sequences)}
    blocks = [(order[key], start, ix) for (key, start), ix in cache.index.items()]
    sha = hashlib.sha256(repr((cache.length, blocks, cache.shapes)).encode())
    size = 0
    for name, value in sorted(vars(cache).items()):
        if torch.is_tensor(value):
            sha.update(repr((name, value.dtype, value.shape, value.stride())).encode())
            size += value.numel() * value.element_size()
            # Bound the scratch D2H buffer even for a full-round board.
            for part in value.flatten().split(2**20):
                sha.update(part.cpu().numpy())
    return sha.hexdigest(), size


class _Tables:
    """Time only the joins made directly by these two constructors."""
    def __init__(self):
        self.joins = self.bytes = 0
        self.seconds = 0.

    def concatenate(self, *args, **kwargs):
        start = perf_counter()
        table = np.concatenate(*args, **kwargs)
        self.seconds += perf_counter() - start
        self.joins += 1
        self.bytes += table.nbytes
        return table


def stage(sequences, spec, length, device, arm, profile=False):
    source, build = {'stock': (resident, resident.Resident),
                     'seat': (host_bench, SeatResident)}[arm]
    tables = _Tables()
    if device.type == 'cuda':
        torch.cuda.synchronize(device)
    # Run the extra table timers separately from the uninstrumented trials.
    measured = SimpleNamespace(**dict(vars(np), concatenate=tables.concatenate)) if profile else np
    with patch.object(source, 'np', measured):
        start = perf_counter()
        cache = build(sequences, spec, length, 'cpu', beliefs=False)
        prepared = perf_counter()
        if device.type == 'cuda':
            upload(cache, device)
            torch.cuda.synchronize(device)
        end = perf_counter() if device.type == 'cuda' else prepared
    info = dict(host_s=prepared-start, upload_s=end-prepared, total_s=end-start)
    if profile:
        info.update(join_s=tables.seconds, joins=tables.joins, joined_bytes=tables.bytes,
                    other_host_s=info['host_s']-tables.seconds)
    signature, size = fingerprint(cache)
    return dict(**info, staged_bytes=size, sha256=signature)


def check_updates(capture):
    """Check real learner inputs through both passes without publishing anything."""
    expected, vectors = pack_bench.trial(*capture, 'skip')
    with patch.object(pack_bench, 'Resident', SeatResident):
        actual, other = pack_bench.trial(*capture, 'skip')
    if (expected['metrics'] != actual['metrics'] or expected['state_sha256'] != actual['state_sha256']
            or not all(torch.isfinite(x).all() and torch.equal(x, y)
                       for x, y in zip(vectors, other, strict=True))):
        raise RuntimeError('Changed model, AdamW state, metrics or dense FP32 probe')
    return dict(passes=len(expected['metrics']), state_sha256=expected['state_sha256'],
                steps=[m['steps'] for m in expected['metrics']],
                choices=[m['choices'] for m in expected['metrics']])


def benchmark(opts):
    torch.set_num_threads(1)
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    if opts.fresh:
        capture = pack_bench.capture(opts)
        net, _, sequences, args = capture
        spec, length = net.spec, args.length
    else:
        sequences, spec, length, _ = host_bench.replay(opts)
    emit(games=opts.games, iteration=opts.iteration, profile=spec['profile'], length=length,
         device=opts.device, synthetic_behavior=not opts.fresh,
         rows=sum(len(s.rows) for s in sequences))
    expected = None
    arms = {'stock': [], 'seat': []}
    for i in range(opts.repeat + 2):
        for arm in (arms if i % 2 == 0 else reversed(arms)):
            profile = i == opts.repeat + 1
            record = stage(sequences, spec, length, torch.device(opts.device), arm, profile)
            if expected is None:
                expected = record['sha256']
            if record['sha256'] != expected:
                raise RuntimeError('Changed cache data, strides or seat/block mapping')
            emit(arm=arm, cold=i == 0, instrumented=profile, **record)
            if i and not profile:
                arms[arm].append(record)
    warm = {arm: {k: median(d[k] for d in records) for k in ('host_s', 'upload_s', 'total_s')}
            for arm, records in arms.items()}
    if opts.check_ppo:
        emit(**check_updates(capture))
    emit(warm=warm, exact_cache=True, speedup=warm['stock']['total_s']/warm['seat']['total_s'])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('--iteration', type=int, default=0)
    parser.add_argument('--games', type=positive, default=32)
    parser.add_argument('--exe', type=Path)
    parser.add_argument('--repeat', type=positive, default=4)
    parser.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    parser.add_argument('--fresh', action='store_true')
    parser.add_argument('--check-ppo', action='store_true')
    parser.add_argument('--runtime')
    parser.add_argument('--audit-workers', type=positive)
    opts = parser.parse_args()
    if opts.iteration < 0 or not opts.fresh and (opts.check_ppo or opts.runtime or opts.audit_workers):
        parser.error('Use a nonnegative iteration and --fresh for PPO or referee options')
    opts.epochs = 2
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    benchmark(opts)
