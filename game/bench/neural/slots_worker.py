"""E276 frozen stock vs both compact projections. No sampling or training.

One process per device, preserving every original E268 frame. Run a cold
pair and two counterbalanced warm pairs. Abandon the benchmark on CUDA OOM,
any silently dropped capture, or changed behavior. --preflight only verifies
the CPU replay, checkpoint and projected shapes, without inference.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_slots import Projected, capture, load, stock, trial, volume


def emit(**record):
    print(json.dumps(record, allow_nan=False), flush=True)


def counters(actor, mode):
    graphs = actor.graphs
    pair = [graphs] if mode == 'stock' else [graphs.normal, graphs.packed]
    if any(g.oom for g in pair):
        raise RuntimeError('CUDA graph exhaustion')
    return dict(captures=[len(g.entries) for g in pair], calls=[g.replays for g in pair])


def run(args):
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    device = 'cpu' if args.preflight else 'cuda'
    if not args.preflight:
        if torch.cuda.device_count() != 1 or not torch.cuda.is_bf16_supported(including_emulation=False):
            raise RuntimeError('Require a single assigned CUDA device with BF16')
        total = torch.cuda.get_device_properties(0).total_memory
        limit = min(21 << 30, total * 9 // 10)
        torch.cuda.set_per_process_memory_fraction(limit / total)
    spec = torch.load(args.checkpoint, map_location='cpu', weights_only=True, mmap=True)['schema']
    schedule = json.loads(args.file.read_bytes())
    if (spec.get('profile') != 'manual-compact-6-pass' or spec['version'] != 2
            or spec['dimensions'] != dict(state=48, board=32, actions=36)
            or schedule['games'] != 432 or schedule['parallel'] != 384
            or any(schedule.get(k) is not True for k in
                   ('forced_passes', 'live_ice', 'subroutines', 'captions', 'run_history'))
            or any(schedule.get(k, False) is not False for k in ('corp_text', 'access_links', 'current_links'))):
        raise ValueError('Require the full E268 v6-pass workload')
    net, state = load(args.checkpoint, spec, device)
    if state['metadata'].get('teacher_free') is not True or len(net._board_reads) != 2:
        raise ValueError('Expected frozen Scratch with two board reads')
    net.eval()
    emit(checkpoint=hashlib.sha256(args.checkpoint.read_bytes()).hexdigest(),
         teacher_free=True, profile=spec['profile'], device=device, cuda_graphs=not args.preflight)
    frames, _, _ = capture(args.file, args.exe, 432)
    counts = volume(frames, 'both')
    if args.preflight:
        emit(volume=counts)
        return
    emit(volume=counts, total_bytes=total, limit_bytes=limit)
    actors = [('stock', stock(net, 432)), ('both', Projected(net, 432, 'both'))]
    expected = None
    for i in range(3):
        for mode, actor in reversed(actors) if (i + args.reverse) % 2 else actors:
            before = counters(actor, mode)
            record = trial(actor, frames)
            after = counters(actor, mode)
            calls = [a-b for a, b in zip(after['calls'], before['calls'], strict=True)]
            captured = len(frames) - counts['dynamic']
            normal = counts['stock_graphs']
            wanted = [captured] if mode == 'stock' else [normal, captured - normal]
            if (calls != wanted or record['fallback'] != counts['dynamic'] or
                    (i and before['captures'] != after['captures'])):
                raise RuntimeError('Unexpected graph replay or fallback')
            signature = tuple(record[k] for k in ('digest', 'upload_bytes', 'readback_bytes'))
            if expected is not None and expected != signature:
                raise RuntimeError('Changed behavior, histories or traffic')
            expected = signature
            record.update(iteration=i, mode=mode, calls=calls, captures=after['captures'],
                          peak_allocated=torch.cuda.max_memory_allocated(),
                          peak_reserved=torch.cuda.max_memory_reserved())
            emit(**record)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('file', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--checkpoint', type=Path, required=True)
    parser.add_argument('--reverse', action='store_true')
    parser.add_argument('--preflight', action='store_true')
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    os.environ.setdefault('TRACE7_POLICY_THREADS', '1')
    run(parser.parse_args())
