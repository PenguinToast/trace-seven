"""E929. Replay a descriptor-only hot actor on a retained E849 frame stream.

Run the training Python from the operator game/ with CUDA hidden:
  python -IB bench/neural/indexed_batch.py a b
One CPU, no weights or training. The stock and candidate paths share Rust
validation and packet bytes. Timing stops before sampling and send. See play().
"""
import argparse
import ast
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import random
from struct import iter_unpack, Struct
import subprocess
import sys
import tarfile
from time import perf_counter
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import request_trial as reference
from request_trial import require, digest

ENTRY = Struct('<8i')
SEATS = ('corp', 'runner')
NATIVE = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
ARENA = 'f074ad15e6cab1585301b8f424f8412d2fe3bc076454efc6d681746f1c3792ed'
PINS = reference.PINS | {
    'descriptor_carry.py': 'f4b85eebee36fd5df5972920317dcb0b295d8e7e9ff44ea31d4e7bd7ddeae535',
    'inference.py': '3a6c702910c0a1748eb83dd803489d73ac23d9dbef9b1307540485d3d69770f9',
}


def frozen(*, transport=None):
    """Use the reviewed E900 driver and control routing up to memory.step."""
    import native
    for name, pin in PINS.items():
        require(digest((HERE/name).read_bytes().replace(b'\r\n', b'\n')) == pin, 'Changed '+name)
    prefix = '.neural/bounded-ab-source/bench/neural/'
    pins = {prefix+'native.py': NATIVE, prefix+'arena.py': ARENA}
    sources = {}
    with tarfile.open('.neural/cloud-stride-e900/inputs.tar.gz', 'r|gz') as archive:
        for item in archive:
            if item.name in pins:
                require(item.isfile() and 0 < item.size < 500_000, 'Unexpected actor member')
                data = archive.extractfile(item).read()
                require(digest(data) == pins[item.name], 'Changed frozen actor')
                if transport is not None and item.name == prefix+'native.py':
                    data = transport(data)
                sources[Path(item.name).name] = ast.parse(data)
                if len(sources) == 2:
                    break
    scope = vars(native).copy()
    # No training entry points or archive imports. Keep the ordinary driver's
    # header and terminal guards, deferred hashes and move dispatch intact.
    funcs = [x for x in sources['native.py'].body if getattr(x, 'name', '') in
             ('Driver', 'read', 'manual_profile')]
    for x in sources['arena.py'].body:
        if getattr(x, 'name', '') == '_draws':
            funcs.append(x)
        if getattr(x, 'name', '') == '_decide':
            # Isolate the actual packed, all-net route. Stop exactly at step()
            # and return the seats that _submit would hash and record.
            loop, = [y for y in x.body if isinstance(y, ast.For)]
            branch, = [y for y in loop.body if isinstance(y, ast.If)
                       and ast.unparse(y.test) == 'packed_rollout']
            branch.body = [ast.Return(value=ast.Name('seats', ast.Load()))]
            loop.body = loop.body[:loop.body.index(branch)+1]
            funcs.append(x)
    scope.update(descriptor_rows=True)
    exec(compile(ast.fix_missing_locations(ast.Module(body=funcs, type_ignores=[])), 'E900-actor', 'exec'), scope)
    return SimpleNamespace(**{k: scope[k] for k in ('Driver', '_draws', '_decide')})


class Frame:
    """One ordered frame instead of a request dict and borrowed slice per row."""
    def __init__(self, data, rows, deals):
        self.data, self.rows, self.deals = data, rows, deals
        self.drained = False

    def __len__(self):
        return len(self.deals)

    def seats(self):
        return [(i, SEATS[seat]) for i, seat in zip(self.deals, self.rows[:, 1].tolist(), strict=True)]

    def legacy(self):
        require(not self.drained, 'Expired frame')
        return [dict(i=i, side=SEATS[seat], pilot='net', row=self.data[2*p:2*(p+n)])
                for i, seat, p, _, _, n, _, _ in ENTRY.iter_unpack(self.rows)]

    def drain(self, driver):
        require(not self.drained and driver._unhashed is self, 'Changed deferred frame')
        for i, _, p, _, _, n, _, _ in ENTRY.iter_unpack(self.rows):
            h = driver.hashes[i]
            h.update((2*n).to_bytes(4, 'little'))
            h.update(self.data[2*p:2*(p+n)])
        driver._unhashed = []
        self.drained = True


def direct(base, torch, header_type):
    """One primary, all seats neural, no interleaving, search or auxiliary requests."""
    class Direct(base):
        def driver(self, cls):
            class Driver(super().driver(cls)):
                def drain_hashes(self):
                    if isinstance(self._unhashed, Frame):
                        self._unhashed.drain(self)
                    else:
                        super().drain_hashes()
            return Driver

        def requests(self, driver, header, body, n):
            hook = self.hook
            require(driver.shadow and driver.forced_passes and driver.defer_hashes
                    and driver.on_frame is None and not driver.keep_frame and driver.registrations is None
                    and driver.width == 384 and len(driver.jobs) == 432 and self.pending is None
                    and hook.driver is driver and not driver._unhashed, 'Expected one indexed primary')
            rows = self.index.rows(header, body)
            deals = rows[:, 0].tolist()
            # Rust rejects duplicate, retired and out-of-bounds IDs. Retain
            # the driver's separate refill and complete-active-set checks.
            if driver.started < len(driver.jobs):
                for i in deals:
                    if i == driver.started:
                        driver.active.add(i)
                        driver.started += 1
                    elif i > driver.started:
                        raise ValueError('Out-of-order refill')
            require(len(deals) == n == len(driver.active) and set(deals) == driver.active, 'Missing live deal')
            driver.pending = list(zip(deals, rows[:, 4].tolist(), strict=True))
            skip = header_type.unpack(header)[3]*16
            if skip:
                rows[:, 2] -= skip//2
            data = memoryview(body)[skip:]
            prefix = 4+rows.nbytes
            total = prefix+len(data)
            if hook.host is None or hook.host.numel() < total:
                hook.host = torch.empty(1 << (total-1).bit_length(), dtype=torch.uint8, pin_memory=hook.pinned)
                hook.raw = memoryview(hook.host.numpy())
            hook.raw[:4] = n.to_bytes(4, 'little')
            hook.raw[4:prefix] = memoryview(rows).cast('B')
            hook.raw[prefix:total] = data
            hook.packet = hook.host[:total]
            b, a, peak = rows[:, [3, 4, 6]].max(axis=0).tolist()
            hook.stats = n, b, a, peak, int(rows[:, 7].sum())
            # No view of mutable packet memory. The driver cannot receive
            # another frame until send has validated and hashed these rows.
            rows.flags.writeable = False
            self.pending = driver._unhashed = Frame(data, rows, deals)
            return self.pending

        def consume(self, batch):
            require(batch is self.pending is self.hook.driver._unhashed and not batch.drained,
                    'Changed indexed order or lifetime')
            self.pending = None
            return self.hook.stats[:3]

    return Direct


def seed(seats, generators, key):
    for seat in seats:
        if seat not in generators:
            generators[seat] = random.Random(json.dumps([929, key, *seat]))


class Replay:
    def __init__(self, api, cls, indexed, spec):
        from compact_packet import Hook
        from descriptor_carry import Frames
        from inference import bucket
        self.bucket, self.Frames = bucket, Frames
        self.api, self.indexed = api, indexed
        self.out = BytesIO()
        proc = SimpleNamespace(stdin=self.out)
        jobs = [dict(index=i, corp='net', runner='net') for i in range(432)]
        self.actor = cls(reference.LIBRARY)
        flags = {k: spec.get(k, False) for k in ('live_ice', 'subroutines', 'captions', 'run_history',
                                                  'corp_text', 'access_links', 'current_links')}
        self.driver = self.actor.driver(api.Driver)(proc, jobs, 384, True, shadow=True, defer_hashes=True, **flags)
        require(all(j['corp'] == j['runner'] == 'net' for j in jobs), 'Wrong actor')
        self.actor.hook = Hook(self.actor.index, self.driver, pinned=False)
        self.results, self.generators, self.seen = [], {}, set()
        self.rng_key = spec.get('seed')
        self.pre = self.post = self.tail = self.cold = 0.
        self.calls = self.rows = self.fallback = 0

    def play(self, header, body, answers):
        """Time receive through graph selection, then hash, copy and RNG work.

        Frozen replies keep every replay on the same trajectory. No CUDA,
        network, logits, sampling, record or credit. Release the private row
        copies after checking each frame instead of storing whole histories.
        """
        d, actor = self.driver, self.actor
        source = iter((header, body))
        d.process.stdout = SimpleNamespace(read=lambda n: next(source))
        started = perf_counter()
        result = d.receive(0)
        self.results.extend(result['results'])
        batch = result['batch']
        if not batch:
            require(not answers and not d.remaining[0], 'Empty active frame')
            return None
        if not self.indexed:
            batch = list(batch)
            seed(((x['i'], x['side']) for x in batch), self.generators, self.rng_key)
            seats = self.api._decide(batch, {'net': None}, None, None, self.generators, True,
                                     {}, True, 1., packed_rollout=True, drain_hashes=d.drain_hashes)
        n, b, a = actor.consume(batch)
        key = self.bucket(n, b, a, compact=True)
        cold = key is None or key not in self.seen
        if cold:
            self.seen.add(key)
            self.fallback += n
            legacy = batch.legacy() if self.indexed else batch
        ready = perf_counter()
        d.drain_hashes()
        if self.indexed:
            seats = batch.seats()
            seed(seats, self.generators, self.rng_key)
        skip = int.from_bytes(header[12:16], 'little')*16
        store = self.Frames()
        rows = store.retain(memoryview(body)[skip:], actor.index.buf[:n])
        draws = self.api._draws(seats, self.generators)
        elapsed = perf_counter()-started
        self.calls += 1
        self.rows += n
        self.pre += ready-started
        self.post += elapsed-(ready-started)
        if n <= 32:
            self.tail += ready-started
        if cold:
            self.cold += ready-started
            require([(r['i'], r['side']) for r in legacy] == seats
                    and all(r['pilot'] == 'net' and r['row'] == x.data.cast('B') for r, x in zip(legacy, rows, strict=True)),
                    'Changed fallback')
        require(n == len(answers) and all(row.flags.writeable for row in rows), 'Invalid retained rows')
        d.send(0, answers)
        return actor.hook.stats, seats, draws.tobytes(), store.frames[0][0]


def compare(api, methods, arm):
    # ABBA within each frame, BAAB on the next. Stream the real simulator
    # once per tape to avoid four full retained datasets during CPU scoring.
    import numpy as np
    work, meta, tape, pin = reference.transport.reference(reference.transport.ROOT, arm)
    require(digest(reference.EXE.read_bytes()) == reference.BIN, 'Changed stock simulator')
    states = [Replay(api, methods[i], i == 1, json.loads(work.read_bytes())) for i in (0, 1, 1, 0)]
    order = [0, 1, 2, 3]
    packets, replies = sha256(), BytesIO()
    env = dict(os.environ)
    for key in ('TRACE7_WIRE_LISTS', 'TRACE7_FRAME_FD', 'TRACE7_REPLAY_REJECTIONS', 'TRACE7_BOARD_REUSE'):
        env.pop(key, None)
    with subprocess.Popen([reference.EXE, 'shadow-policy', work], env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        try:
            for j, (size, n, done, head, raw, reply) in enumerate(tape):
                header, body = child.stdout.read(16), child.stdout.read(size)
                require(digest(header) == head and digest(body) == raw, 'Changed source frame')
                answers = [x for x, in iter_unpack('<I', reply)]
                results = [None]*4
                for i in order:
                    results[i] = states[i].play(header, body, answers)
                if n:
                    check = results[0]
                    hooks = [s.actor.hook for s in states]
                    payload = hooks[0].raw[:hooks[0].packet.numel()]
                    packets.update(payload)
                    for hook, result in zip(hooks[1:], results[1:], strict=True):
                        require(result[:3] == check[:3] and np.array_equal(result[3], check[3])
                                and hook.packet.numel() == len(payload)
                                and np.array_equal(hook.packet.numpy(), hooks[0].packet.numpy()),
                                'Changed seats, draws, retained data or indexed packet')
                    replies.write(reply)
                    require(child.stdin.write(reply) == len(reply), 'Short replay')
                    child.stdin.flush()
                order = [0, 1, 2, 3] if j % 2 else [2, 3, 0, 1]
            child.stdin.close()
            require(child.wait(20) == 0 and not child.stdout.read(1), 'Unexpected replay exit')
        except BaseException:
            child.kill()
            raise
    for s in states:
        d = s.driver
        hashes = digest(b''.join(h.digest() for h in d.hashes))
        require((packets.hexdigest(), hashes) == reference.REFERENCE[arm]
                and not d.remaining[0] and not d.active and d.started == len(s.results) == 432
                and s.rows == meta['rows'] and d.trace == states[0].driver.trace
                and s.results == states[0].results and s.out.getvalue() == replies.getvalue(), 'Changed transcript')
        print(json.dumps(dict(arm=arm, tape=pin, direct=s.indexed, rows=s.rows, calls=s.calls,
                              fallback_rows=s.fallback, pre_s=s.pre, post_s=s.post, tail_pre_s=s.tail,
                              cold_pre_s=s.cold, total_s=s.pre+s.post), allow_nan=False), flush=True)
        s.actor.hook = None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('arms', nargs='+', choices=('a', 'b'))
    args = parser.parse_args()
    require(len(set(args.arms)) == len(args.arms), 'Duplicate replay')
    cpu = reference.limit()
    import torch
    from compact_packet import HEADER
    from stock_upload import Primary
    torch.set_num_threads(1)
    require(not torch.cuda.is_available(), 'Use CPU only')
    print(json.dumps(dict(cpu=cpu)), flush=True)
    api = frozen()
    for arm in args.arms:
        compare(api, (Primary, direct(Primary, torch, HEADER)), arm)


if __name__ == '__main__':
    main()
