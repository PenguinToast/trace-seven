"""E819. Benchmark compact actor input on identical audited rotations.

From game/ compile bench/rust/frame_offsets.rs as a cdylib under .neural
and run python -IB bench/neural/frame_offsets.py a (then b) in the local
training environment. No simulator, audit or training settings are changed.
"""
import argparse
import ctypes as c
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

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_guard import Guard
from dual_report import require
from frame_scatter import address
import native
from native_forward import Forward
from native_replay import replay
from page_bench import SPEC
from runner_trial import EXE, EXE_SHA, BASE, PINS


class Index:
    """One synchronous decoder. Output is borrowed until the next call."""
    def __init__(self, library, games, width):
        require(0 < width <= games <= 16384, 'Invalid recurrent address range')
        self.games = games
        self.buf = np.empty((width, 8), dtype=np.int32)
        self.decode = c.CDLL(str(library.resolve(strict=True))).frame_offsets_v1
        self.decode.argtypes = [c.c_char_p, c.c_size_t, c.c_uint32, c.c_uint32,
                                c.c_uint32, c.c_void_p, c.c_uint32]
        self.decode.restype = c.c_int32

    def rows(self, header, body):
        _, size, n, done = native.HEADER.unpack(header)
        require(type(body) is bytes and size == len(body) and n <= len(self.buf)
                and self.decode(body, size, n, done, self.games, self.buf.ctypes.data,
                                len(self.buf)) == n, 'Invalid compact frame')
        return self.buf[:n]


def accept(driver, entries, body):
    """After Driver's header, retirements and callbacks. Keep exact audit bytes."""
    data = memoryview(body)
    pending, deferred = [], []
    for deal, _, at, _, moves, size, _, _ in entries.tolist():
        if deal == driver.started and deal < len(driver.jobs):
            driver.started += 1
            driver.active.add(deal)
        if deal not in driver.active:
            raise ValueError('Invalid deal or refill order')
        pending.append((deal, moves))
        deferred.append((deal, data[2*at:2*(at+size)]))
    # Unique deals are mandatory in the decoder, including retired deals.
    require(len(pending) == len(driver.active), 'Missing live deal')
    driver.pending, driver._unhashed = pending, deferred


class Indexed(Exception):
    """Stop before the reference parses a second time. Offline timing only."""


class Hook:
    def __init__(self, index, driver, *, pinned=False):
        self.index, self.driver, self.pinned = index, driver, pinned
        self.host = None

    def __call__(self, header, body):
        self.tick = perf_counter()
        if self.index is None:
            return
        self.stage(header, body)
        raise Indexed

    def stage(self, header, body):
        rows = self.index.rows(header, body)
        accept(self.driver, rows, body)
        # Prefix is one int32 live count and eight int32s per row.
        # Drop terminals from the upload. Adjust offsets by the same amount.
        skip = native.HEADER.unpack(header)[3]*16
        rows[:, 2] -= skip//2
        n = len(rows)
        prefix = 4+rows.nbytes
        total = prefix+len(body)-skip
        if self.host is None or self.host.numel() < total:
            self.host = torch.empty(1 << (total-1).bit_length(), dtype=torch.uint8, pin_memory=self.pinned)
            self.raw = memoryview(self.host.numpy())
        self.raw[:4] = n.to_bytes(4, 'little')
        self.raw[4:prefix] = memoryview(rows).cast('B')
        self.raw[prefix:total] = memoryview(body)[skip:]
        self.packet = self.host[:total]
        b, a, peak = rows[:, [3, 4, 6]].max(axis=0).tolist()
        self.stats = (n, b, a, peak, int(rows[:, 7].sum()))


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
