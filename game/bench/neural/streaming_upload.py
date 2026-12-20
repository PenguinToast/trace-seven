"""E807. From credited sequences through grouped GPU training tables.

Same fixed openings and paired input checks as E804, this time including
construction of the CPU tables. Exclude training, weights and simulation.
"""
import gc
import json
from pathlib import Path
from statistics import median
import sys
from time import perf_counter, thread_time

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compact_upload as test
from row_scatter import Scattered
import streaming_resident


SCATTER = Path('.neural/row-e790/row_scatter.dll').resolve()
ORDER = ('current', 'scatter', 'compact', 'stream')


def construct(sequences, method):
    if method == 'stream':
        return streaming_resident.stage(sequences, test.SPEC, 'cuda')
    if method == 'current':
        host = test.Resident(sequences, test.SPEC, 16, 'cpu', beliefs=False)
    else:
        host = Scattered(sequences, test.SPEC, SCATTER)
    if method == 'compact':
        return test.compact_resident.stage(host, 'cuda', test.LIB)
    return test.dense(host)


def sample(sequences, method):
    gc.collect()
    torch.cuda.synchronize()
    before = torch.cuda.memory_allocated()
    torch.cuda.reset_peak_memory_stats()
    start, cpu = perf_counter(), thread_time()
    layout = construct(sequences, method)
    torch.cuda.synchronize()
    elapsed, work = perf_counter()-start, thread_time()-cpu
    return dict(method=method, seconds=elapsed, cpu_s=work, board_bytes=layout.cache.board.nbytes,
                peak_bytes=torch.cuda.max_memory_allocated()-before)


def run(arm):
    seqs, proof = test.histories(arm)
    args = json.loads((test.BASE/'control'/'graph'/(arm+'-graph')/'args.json').read_bytes())
    reference = construct(seqs, 'current')
    counts = []
    for method in ORDER[1:]:
        candidate = construct(seqs, method)
        counts.append(test.verify(reference, candidate, args, seqs))
        del candidate
    test.require(len(set(counts)) == 1 and min(counts) > 0, 'Changed PPO workload')
    del reference
    # Each path appears in every ordinal position and follows every other.
    order = ORDER if arm == 'a' else ORDER[::-1]
    rows = [sample(seqs, order[(start+i) % 4]) for start in range(4) for i in (0, 1, 3, 2)]
    stats = {mode: {key: median(r[key] for r in rows if r['method'] == mode)
                    for key in rows[0] if key != 'method'} for mode in ORDER}
    print(json.dumps(dict(proof, batches=counts[0], gpu=torch.cuda.get_device_name(),
                          results=stats, samples=rows), allow_nan=False), flush=True)


if __name__ == '__main__':
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    with test.device_lock(), torch.no_grad():
        for arm in 'ab':
            run(arm)
