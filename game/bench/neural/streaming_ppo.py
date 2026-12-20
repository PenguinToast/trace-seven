"""E808. Replay two archived E542 Scratch updates with dense and streaming staging.

Use the E627 parent and graph training fixture. Recompute behavior once on the
local GPU. Check both PPO shuffles and the final local parameter+optimizer hash.
Only time training-table construction through both PPO passes. Never save weights.
"""
import gc
import json
from pathlib import Path
import sys
from time import perf_counter
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_trial as reference
from frame_scatter import device_lock
from stream_fixture import require
from streaming_upload import construct, test


def update(parent, seqs, seed, mode):
    gc.collect()
    torch.cuda.synchronize()
    torch.cuda.reset_peak_memory_stats()
    before = torch.cuda.memory_allocated()
    start = perf_counter()
    layout = construct(seqs, mode)
    torch.cuda.synchronize()
    staged = perf_counter()-start
    peak = torch.cuda.max_memory_allocated()-before
    # The fixture normally constructs the layout from two already-staged
    # caches. Substitute the prepared object at that boundary only.
    with patch.object(reference.encoder_pack, 'Layout', return_value=layout) as factory:
        stats, shuffle, _ = reference.trial(parent, None, layout.cache, seed, 'graph', test.LIB)
        factory.assert_called_once_with(None, layout.cache, test.LIB)
    return stats, shuffle, staged, peak


def run(arm):
    lane = 0
    seed = reference.SEEDS['span-'+arm][lane]
    torch.manual_seed(seed)
    parent = reference.policy(arm).to('cuda')
    seqs, marker, proof = reference.collect(parent, arm, lane, 'cuda')
    gc.collect()
    torch.cuda.empty_cache()
    require(len(seqs) == 864 and proof['games'] == 432, 'Incomplete archived pair')
    print(json.dumps(dict(arm=arm, **proof)), flush=True)
    first = None
    for i, mode in enumerate(('current', 'stream', 'stream', 'current') if arm == 'a'
                             else ('stream', 'current', 'current', 'stream')):
        stats, shuffle, staged, peak = update(parent, seqs, seed, mode)
        require(shuffle == marker['shuffle'] and all(
            m['padding'] == archived['ppo']['padding'] and m['choices'] == proof['decisions']
            for m, archived in zip(stats['metrics'], marker['log'][-3:-1], strict=True)),
            'Wrong selection, shuffle or batch shapes')
        if first is None:
            first = stats['digest']
        require(first == stats['digest'], 'Staging changed the local update')
        print(json.dumps(dict(arm=arm, i=i, mode=mode, digest=first, staging_s=staged, peak_bytes=peak,
                              epochs_s=stats['epochs_s'], ppo_s=stats['total_s'],
                              seconds=staged+stats['total_s'], allocation_MiB=stats['allocation_MiB']),
                         allow_nan=False), flush=True)


if __name__ == '__main__':
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    torch.utils.deterministic.fill_uninitialized_memory = False
    with device_lock():
        for arm in 'ab':
            run(arm)
