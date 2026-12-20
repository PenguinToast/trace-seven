"""E846. Carry compact input descriptors through credit into CPU PPO staging.

From game/ use descriptor_stage.py a and b with the E825 environment and
CUDA hidden. Each opening replays the archived actions through Rust once
against the TypeScript receipts. No policy inference or optimizer steps.
The pre-action scores and memories are synthetic as in page_bench.py.
"""
import argparse
import gc
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import sys
from time import perf_counter, thread_time
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _record
from compact_packet import HEADER, Index
from descriptor_carry import Frames
import native
from native_replay import replay
from stream_fixture import checked, require
import streaming_resident as stream
from wire import words


ROOT = Path('.neural/offset-pair-e825/graph')
EXE = Path('.neural/engine-e769/trace7-sim.exe')
INDEX = Path('.neural/frame_offsets.dll')
SPEC = dict(version=2, dimensions=dict(state=48, board=32, actions=36))
ROLLOUT = {
    'a': '82362c24c520dd02570c6eae7c6b1a6a7938fa319b7c812960d85821f5cb858a',
    'b': '974cf466ba8a9e473d0a8a7df5395d99f678a4712d3cf3336cfb5a3e56975b41',
}
PINS = {
    'a': ('65f403b7a0bbca24a5f1a3fba571c9717d563fe7a6d049c7fb3959d3efbc5044',
          '717efe3f689c5de11d4faee67629196bc2361dceba556153836555e7103b293f',
          'e06482d9c0541a56c365fa3cf5d558310200b7028ddaf4eb2437bc39e2e2f9d1'),
    'b': ('074f16a629decb88c1751b6930dab4e5d71ee65618a89150bbf278894e0debbf',
          '66066abf17a9033a4b6f2165de143b859227afdc9268c991907dad3fd6e8ea5a',
          '986e7e733f6a0a0b0e2d50f1a2ee1b608cc6d29d283f2453a89093d097fe5076'),
}


def capture(arm):
    """Capture immutable wire frames. Decode the same descriptors as stock_upload."""
    checked(EXE, '3b109a0b476112e5e73bb9a7be0b22d40ee153f16ab65ff8f85fee77d051f383')
    checked(INDEX, '40e2c3c5345b3fc9335a6cdecd901dbd1bd18098f424e1c5d5d6bd184ca3f210')
    checked(stream.LIBRARY, 'a8efb3d47952ea4c9c9920dd8ea3ee4f799ee5f7907ad838d59bbf9f74eef880')
    path = ROOT/(arm+'-graph')/'0000.json'
    spec, moves, audit = (json.loads(checked(path.with_suffix(ext), pin))
                          for ext, pin in zip(('.json', '.choices.json', '.audit.json'), PINS[arm], strict=True))
    require(spec['parallel'] == 384 and spec['games'] == 432 and not audit['replayed']
            and not audit['disputed'], 'Expected an unrepaired opening')
    wire, read = [], native.read

    def record(pipe, size):
        body = read(pipe, size)
        wire.append(body)
        return body

    with patch.object(native, 'read', record):
        report = replay(path, EXE)
    require(report['complete'] == 432 and not report['recovered'], 'Incomplete TS evidence')
    results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
               for r in audit['checked']]
    index = Index(INDEX, 432, 384)
    rng = np.random.default_rng(8)
    frames, cursors = [], list(map(iter, moves))
    pairs = iter(wire)
    for header, body in zip(pairs, pairs, strict=True):
        _, _, n, done = HEADER.unpack(header)
        if not n:
            continue
        entries = index.rows(header, body).copy()
        # Exclude terminal information, including other games' outcomes.
        data = memoryview(body)[16*done:]
        entries[:, 2] -= 8*done
        seats = [(i, native.SEATS[s]) for i, s in entries[:, :2].tolist()]
        raw = [data[2*p:2*(p+k)] for p, k in entries[:, [2, 5]].tolist()]
        answers = [next(cursors[i]) for i, _ in seats]
        width = int(entries[:, 4].max())
        output = rng.uniform(-1., 0., (n, width+193)).astype(np.float32)
        frames.append((data, entries, seats, raw, answers, output, width))
    require(all(next(it, None) is None for it in cursors)
            and sum(len(f[1]) for f in frames) == report['rows'], 'Wrong indexed transcript')
    return frames, results, report


def fingerprint(layout):
    """Bind every staged array, cache index and recurrent shape outside timing."""
    cache = layout.cache
    digest = sha256()
    index = {(id(s), j): (i, j) for i, s in enumerate(cache.sequences)
             for j in range(0, len(s.rows), stream.LENGTH)}
    for v in (layout.counts, cache.shapes, [(index[k], n) for k, n in cache.index.items()]):
        digest.update(repr(v).encode())
    for value in (layout.widths, *layout.tables, layout.prior, layout.back, layout.starts, layout.width,
                  layout.columns, layout.bits, cache.targets, cache.hidden, cache.board, cache.actions,
                  cache.states, cache.info, cache.rows, cache.bpos, cache.apos, cache.valid):
        a = np.asarray(value)
        digest.update(repr((a.shape, a.dtype, a.strides)).encode())
        digest.update(np.ascontiguousarray(a))
    return digest.hexdigest()


def trial(frames, results, carry, check):
    gc.collect()
    start, cpu = perf_counter(), thread_time()
    storage = Frames() if carry else None
    pending = {}
    for data, meta, seats, raw, moves, output, width in frames:
        rows = storage.retain(data, meta) if carry else [words(row).copy() for row in raw]
        _record(pending, seats, rows, moves, output.copy(), width, False)
    for (i, side), trajectory in pending.items():
        trajectory[-1][0][3] = 1 if results[i]['winner'] == side else -1
    histories = [pending[k] for k in sorted(pending)]
    del pending, trajectory, rows
    recorded = perf_counter()
    seqs, masks, rollout, behavior, count, _ = native._prepare_credit(results, histories, 432, False, None)
    del histories
    require(not masks, 'Unexpected supervision')
    credited = perf_counter()
    layout = (storage.stage(seqs, SPEC, 'cpu', stream.LIBRARY) if carry else stream.stage(seqs, SPEC, 'cpu'))
    staged, cpu_end = perf_counter(), thread_time()
    proof = dict(rollout=rollout.hexdigest(), behavior=behavior.hexdigest(), choices=count,
                 tables=fingerprint(layout) if check else None)
    release, free_cpu = perf_counter(), thread_time()
    del layout, seqs, storage
    freed = perf_counter()-release
    return proof, dict(record=recorded-start, credit=credited-recorded, stage=staged-credited,
                       release=freed, total=staged-start+freed, cpu=cpu_end-cpu+thread_time()-free_cpu)


def main(arm):
    torch.set_num_threads(1)
    frames, results, report = capture(arm)
    print(json.dumps(dict(arm=arm, replay=report, frames=len(frames))), flush=True)
    samples = {'row': [], 'carry': []}
    first = None
    for i, code in enumerate('ababba' if arm == 'a' else 'babaab'):
        name = 'carry' if code == 'b' else 'row'
        proof, times = trial(frames, results, code == 'b', i < 2)
        if first is None:
            first = proof
        require(proof['rollout'] == ROLLOUT[arm] and proof == (first if i < 2 else dict(first, tables=None)),
                'Changed rollout or PPO input')
        if i >= 2:
            samples[name].append(times)
        print(json.dumps(dict(mode=name, warmup=i < 2, proof=proof, **times)), flush=True)
    timing = {k: {m: median(r[m] for r in xs) for m in xs[0]} for k, xs in samples.items()}
    print(json.dumps(dict(arm=arm, median=timing)), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('arm', choices=('a', 'b'))
    main(parser.parse_args().arm)
