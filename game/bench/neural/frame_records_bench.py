"""E747. Time private training storage through the last history's release.

From game/ use frame_records_bench.py a and b with CUDA hidden.
Each trial uses the identical accepted E726 frames and action sequence.
Synthetic pre-action outputs come from page_bench.capture. This is a CPU
storage benchmark, excluding inference, audit, PPO and device transfer.
"""
import gc
from hashlib import sha256
import json
from pathlib import Path
import sys
from time import perf_counter, thread_time

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _record
from frame_records import retain
from native import _prepare_credit
from page_bench import capture, fingerprint, SPEC, LENGTH
from resident import Resident
from runner_trial import EXE, EXE_SHA, BASE, PINS
from stream_fixture import require
from wire import words


def stage(frames, results, shared):
    pending = {}
    for frame, moves, output, width in frames:
        seats = [(x['i'], x['side']) for x in frame]
        rows = retain(frame) if shared else [words(x['row']).copy() for x in frame]
        _record(pending, seats, rows, moves, output.copy(), width, False)
    for (i, side), trajectory in pending.items():
        trajectory[-1][0][3] = 1 if results[i]['winner'] == side else -1
    return [pending[k] for k in sorted(pending)]


def trial(frames, results, shared):
    gc.collect()
    t0, cpu = perf_counter(), thread_time()
    trajectories = stage(frames, results, shared)
    t1 = perf_counter()
    seqs, _, rollout, behavior, n, _ = _prepare_credit(results, trajectories, len(results), False, None)
    del trajectories
    t2 = perf_counter()
    resident = Resident(seqs, SPEC, LENGTH, 'cpu', beliefs=False)
    t3, c3 = perf_counter(), thread_time()
    proof = dict(rows=rollout.hexdigest(), behavior=behavior.hexdigest(),
                 layout=fingerprint(resident), decisions=n)
    del resident
    t4, c4 = perf_counter(), thread_time()
    del seqs
    t5, c5 = perf_counter(), thread_time()
    return proof, dict(storage='frame' if shared else 'row', record=t1-t0, credit=t2-t1,
                       stage=t3-t2, release=t5-t4, total=(t3-t0)+(t5-t4),
                       cpu=(c3-cpu)+(c5-c4), release_cpu=c5-c4)


def main(arm):
    torch.set_num_threads(1)
    root = BASE/'control'
    raw = (root/(arm+'.json')).read_bytes()
    require(sha256(EXE.read_bytes()).hexdigest() == EXE_SHA and sha256(raw).hexdigest() == PINS[arm],
            'Unexpected E726 inputs')
    path = root/'graph'/(arm+'-graph')/'0000.json'
    spec = json.loads(path.read_bytes())
    source = json.loads(raw)['rounds'][0]
    options = json.loads((path.parent/'args.json').read_bytes())
    require(options['parallel'] == spec['parallel'] == 384 and source['parallel'] == 128
            and all(spec[k] == v for k, v in dict(source, parallel=384).items()), 'Different rotation')
    frames, results, audit = capture(path, EXE)
    require(audit['complete'] == 432 and not audit['recovered'], 'Incomplete rotation')
    volume = sum(len(x['row']) for batch, *_ in frames for x in batch)
    print(json.dumps(dict(arm=arm, wire=volume, frames=len(frames), audit=audit)), flush=True)
    reference = None
    for kind in ('abba' if arm == 'a' else 'baab'):
        proof, timing = trial(frames, results, kind == 'b')
        if reference is None:
            reference = proof
        require(proof == reference, 'Changed trajectory, behavior or resident inputs')
        print(json.dumps(dict(proof=proof, **timing)), flush=True)


if __name__ == '__main__':
    import argparse
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('arm', choices=['a', 'b'])
    main(p.parse_args().arm)
