"""E790. Compare current, seat-wise and native staging on the E726 accepted tapes.

From game/ use scatter_stage.py a or b with CUDA hidden, one thread and
the two local native libraries. No new rollout, optimization or game result.
"""
import argparse
import gc
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import sys
from time import perf_counter, thread_time

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_pack
from frame_records_bench import BASE, EXE, EXE_SHA, LENGTH, PINS, SPEC as BASE_SPEC, capture, stage
from native import _prepare_credit
from resident import Resident
from row_scatter import Scattered
from stage_bench import SeatResident, fingerprint
from stream_fixture import require


SPEC = dict(BASE_SPEC, dimensions=dict(BASE_SPEC['dimensions'], state=48))


def histories(arm):
    root = BASE/'control'
    raw = (root/(arm+'.json')).read_bytes()
    require(sha256(raw).hexdigest() == PINS[arm] and sha256(EXE.read_bytes()).hexdigest() == EXE_SHA,
            'Changed E726 rotation')
    source = json.loads(raw)['rounds'][0]
    path = root/'graph'/(arm+'-graph')/'0000.json'
    spec = json.loads(path.read_bytes())
    require(all(spec[k] == v for k, v in dict(source, parallel=384).items()), 'Wrong opening')
    frames, results, proof = capture(path, EXE)
    require(proof['complete'] == len(results) == 432 and not proof['recovered'], 'Partial input')
    # Synthetic frozen behavior from page_bench, including all recurrent inputs.
    histories = stage(frames, results, False)
    del frames
    seqs, masks, rollout, behavior, n, _ = _prepare_credit(results, histories, 432, False, None)
    require(not masks and len(seqs) == 864 and n > 0, 'Incorrect fixture')
    return seqs, dict(arm=arm, observations=sum(len(s.rows) for s in seqs), choices=n,
                      rollout=rollout.hexdigest(), behavior=behavior.hexdigest())


def trial(seqs, method, native, encoder):
    gc.collect()
    start, cpu = perf_counter(), thread_time()
    if method == 'native':
        cache = Scattered(seqs, SPEC, native)
    else:
        constructor = Resident if method == 'resident' else SeatResident
        cache = constructor(seqs, SPEC, LENGTH, 'cpu', beliefs=False)
    split, cpu_split = perf_counter(), thread_time()
    plan = encoder_pack.build(cache.board.numpy(), cache.actions.numpy(),
                              cache.info.numpy(), cache.rows.numpy(), encoder)
    end, cpu_end = perf_counter(), thread_time()
    digest, size = fingerprint(cache)
    layout = sha256()
    for a in plan:
        layout.update(repr((a.shape, a.dtype, a.strides)).encode())
        layout.update(a)
    return (digest, size, layout.hexdigest()), dict(method=method, build=split-start,
            build_cpu=cpu_split-cpu, planner=end-split, total=end-start, cpu=cpu_end-cpu)


def run(arm, native, encoder):
    torch.set_num_threads(1)
    seqs, evidence = histories(arm)
    print(json.dumps(evidence), flush=True)
    # Balance position in a group, then reverse all comparisons on the other rotation.
    order = ('resident', 'seat', 'native')
    if arm == 'b':
        order = order[::-1]
    samples = []
    reference = None
    for offset in range(len(order)):
        for method in order[offset:]+order[:offset]:
            result, row = trial(seqs, method, native, encoder)
            if reference is None:
                reference = result
            require(result == reference, 'Changed PPO table or shared encoder plan')
            samples.append(row)
            print(json.dumps(row, allow_nan=False), flush=True)
    metrics = ('build', 'build_cpu', 'planner', 'total', 'cpu')
    summary = {m: {k: median(r[k] for r in samples if r['method'] == m) for k in metrics} for m in order}
    print(json.dumps(dict(arm=arm, reference=reference, median=summary), allow_nan=False))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('arm', choices=('a', 'b'))
    p.add_argument('--native', type=Path, default=Path('.neural/row-e790/row_scatter.dll'))
    p.add_argument('--encoder', type=Path, default=Path('.neural/encoder-e627/union_pack.dll'))
    params = p.parse_args()
    run(params.arm, params.native, params.encoder)
