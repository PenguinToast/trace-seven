"""E804. Time the grouped PPO planner and host-to-GPU staging on archived games.

One fixed dense CPU table for both paths. Each timed call includes planning,
any compaction, transfers and synchronization. No weights, training or search.
"""
from copy import copy
import gc
import json
from pathlib import Path
from statistics import median
import sys
from time import perf_counter, thread_time

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compact_resident
from encoder_graph import CAPACITIES
from encoder_pack import Layout
from frame_scatter import device_lock
from learning import batches
from resident import Resident
from scatter_stage import BASE, histories, SPEC
from stream_fixture import require


LIB = Path('.neural/encoder-e627/union_pack.dll').resolve()


def dense(host):
    cache = copy(host)
    cache.device = torch.device('cuda')
    for key, value in vars(host).items():
        if torch.is_tensor(value):
            setattr(cache, key, value.to(cache.device))
    return Layout(host, cache, LIB)


def stage(host, compact):
    gc.collect()
    torch.cuda.synchronize()
    torch.cuda.reset_peak_memory_stats()
    before = torch.cuda.memory_allocated()
    start, cpu = perf_counter(), thread_time()
    layout = compact_resident.stage(host, 'cuda', LIB) if compact else dense(host)
    torch.cuda.synchronize()
    elapsed, work = perf_counter()-start, thread_time()-cpu
    peak = torch.cuda.max_memory_allocated()-before
    board = layout.cache.board
    require(board.is_cuda and layout.cache.info.is_cuda, 'Missing CUDA upload')
    size = sum(v.nbytes for v in vars(layout.cache).values() if torch.is_tensor(v))
    return layout, dict(compact=compact, seconds=elapsed, cpu_s=work, peak_bytes=peak,
                        resident_bytes=size, board_bytes=board.nbytes)


def run(arm):
    seqs, proof = histories(arm)
    host = Resident(seqs, SPEC, 16, 'cpu', beliefs=False)
    args = json.loads((BASE/'control'/'graph'/(arm+'-graph')/'args.json').read_bytes())
    require(args['bucket'] and args['length'] == 16 and args['batch'] == 1024, 'Wrong PPO batches')
    # Warm both allocators. Verify the actual CUDA result separately from timings.
    old, _ = stage(host, False)
    new, _ = stage(host, True)
    groups = verify(old, new, args, seqs)
    del old, new
    rows = []
    order = (False, True, True, False) if arm == 'a' else (True, False, False, True)
    for mode in order*2:
        layout, sample = stage(host, mode)
        rows.append(sample)
        del layout
    def summary(compact):
        subset = [r for r in rows if r['compact'] == compact]
        return {key: median(row[key] for row in subset) for key in rows[0] if key != 'compact'}
    print(json.dumps(dict(proof, batches=groups, board_rows=len(host.board), gpu=torch.cuda.get_device_name(),
                          dense=summary(False), compact=summary(True), samples=rows), allow_nan=False), flush=True)


def verify(old, new, args, seqs):
    require(old.counts == new.counts and np.array_equal(old.widths, new.widths), 'Changed layout')
    for layout in (old, new):
        layout.columns = torch.arange(max(len(layout.columns), max(map(max, CAPACITIES))), device='cuda')
    rng = np.random.default_rng(args['seed'])
    groups = 0
    for _ in range(2):
        for blocks in batches(seqs, 16, 1024, rng, bucket=True):
            compact_resident.compare(old, new, blocks)
            groups += 1
    return groups


if __name__ == '__main__':
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    with device_lock(), torch.no_grad():
        for arm in 'ab':
            run(arm)
