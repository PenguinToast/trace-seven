"""E819. Benchmark compact actor input on identical audited rotations.

From game/ compile bench/rust/frame_offsets.rs as a cdylib under .neural
and run python -IB bench/neural/frame_offsets.py a (then b) in the local
training environment. No simulator, audit or training settings are changed.
"""
import argparse
import gc
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from statistics import median
import sys
from time import perf_counter, thread_time
from types import SimpleNamespace
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_guard import Guard
from compact_packet import Hook, Index, Indexed
from dual_report import require
from frame_scatter import address
import native
from native_forward import Forward
from native_replay import replay
from page_bench import SPEC
from runner_trial import EXE, EXE_SHA, BASE, PINS


def capture(arm):
    root = BASE/'control'
    raw = (root/(arm+'.json')).read_bytes()
    path = root/'graph'/(arm+'-graph')/'0000.json'
    spec = json.loads(path.read_bytes())
    require(sha256(EXE.read_bytes()).hexdigest() == EXE_SHA and sha256(raw).hexdigest() == PINS[arm]
            and spec['parallel'] == 384 and spec['games'] == 432 and spec['forced_passes']
            and all(spec[k] == v for k, v in dict(json.loads(raw)['rounds'][0], parallel=384).items()),
            'Unexpected rotation')
    read, stream = native.read, []
    def record(pipe, size):
        block = read(pipe, size)
        stream.append(block)
        return block
    with patch.object(native, 'read', record):
        proof = replay(path, EXE)
    require(proof['complete'] == 432 and not proof['recovered'] and len(stream) % 2 == 0,
            'Incomplete primary shadow')
    source = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    return spec, stream, choices, source


def trial(tape, guard, index, *, check=None, actor=None):
    require(check is None or actor is None, 'Only one packet consumer')
    spec, stream, choices, source = tape
    gc.collect()
    count = spec['games']
    jobs = [dict(index=i, corp='net', runner='net') for i in range(count)]
    proc = SimpleNamespace(stdin=BytesIO(), stdout=SimpleNamespace(read=lambda size, it=iter(stream): next(it)))
    d = native.Driver(proc, jobs, spec['parallel'], True, shadow=True, defer_hashes=True,
                      **native.manual_features(spec))
    hook = d.on_frame = Hook(index, d, pinned=actor is not None)
    forward = Forward(SimpleNamespace(spec=SPEC, width=192, device=torch.device('cpu')),
                      None, count, optimized=True)
    if actor is not None:
        # _pack allocates a pinned input when the eventual consumer is CUDA.
        forward.model.device = actor.model.device
    # Match ScatterActor's pack-only path. Neither arm widens on the CPU.
    forward._upload = lambda host, n, b, a: (host, b, a)
    capture = []
    prepare = payload = observations = 0
    ends = {}
    start, cpu = perf_counter(), thread_time()
    while d.remaining[0]:
        if index is None:
            response = d.receive(0)
            for result in response['results']:
                ends[result['i']] = result
            batch = response['batch']
            if not batch:
                break
            packet, b, a = forward._pack(batch, address(batch, count))
            stats = (len(batch), b, a, *guard(packet, len(batch), b, a))
        else:
            try:
                final = d.receive(0)
            except Indexed:
                packet, stats = hook.packet, hook.stats
            else:
                require(not final['batch'] and not d.remaining[0], 'Unindexed live frame')
                break
        prepare += perf_counter()-hook.tick
        payload += packet.nbytes
        observations += stats[0]
        capture.append(stats)
        if check:
            check(d, packet, stats, index)
        moves = (actor.decide(d, packet, stats, index) if actor is not None
                 else [choices[i][len(d.trace[i])] for i, _ in d.pending])
        d.send(0, moves)
    wall, cpu = perf_counter()-start, thread_time()-cpu
    require(not d.remaining[0] and not d.pending and not d.active and d.trace == choices
            and [h.hexdigest() for h in d.hashes] == [row['digest'] for row in source],
            'Changed decision transcript')
    if index is None:
        require(len(ends) == count and all(ends[r['deal']]['winner'] == r['winner'] for r in source),
                'Changed outcomes')
    return dict(frames=len(capture), rows=observations, payload=payload, prepare=prepare,
                wall=wall, cpu=cpu, routing=sha256(json.dumps(capture).encode()).hexdigest())


def main(arm):
    torch.set_num_threads(1)
    tape = capture(arm)
    guard = Guard(Path('.neural/guard-e497/actor_guard.dll'))
    index = Index(Path('.neural/frame_offsets.dll'), 432, 384)
    timings, evidence = dict(padded=[], indexed=[]), None
    for i, mode in enumerate('ababba' if arm == 'a' else 'babaab'):
        name = 'padded' if mode == 'a' else 'indexed'
        r = trial(tape, guard, None if mode == 'a' else index)
        evidence = evidence or r['routing']
        require(r['routing'] == evidence, 'Changed actor routing')
        if i >= 2:
            timings[name].append(r)
        print(json.dumps(dict(arm=arm, mode=name, warmup=i < 2, **r)), flush=True)
    print(json.dumps({k: {m: median(r[m] for r in rows) for m in ('prepare', 'wall', 'cpu', 'payload')}
                      for k, rows in timings.items()}))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('arm', choices=['a', 'b'])
    main(p.parse_args().arm)
