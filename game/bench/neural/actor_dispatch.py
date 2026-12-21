"""E1112. Exact wide-call routes over two signed E1100 self-play dispatches.

From operator game/ run actor_dispatch.py ATTEMPT [--export NEW_DIR].
Only the three pinned inputs per job can be exported. No model loading.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import struct
import sys
from tempfile import TemporaryDirectory
from time import perf_counter
from unittest.mock import patch

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from actor_route import Router, build
from compact_packet import HEADER, Index
import curve_replay
from dual_report import require, digest
from inference import bucket


WINDOWS = '1aa65ed990c7126c707e2cdb174a8303e4ec1f2750ba43155943eb7aade80980'
LINUX = '975dd251439f969875f28c0cd0c9aa8a2d095c8f021de9b83a1b3177de15679a'
ROUTER = '4a693f4581cfe3b5902aeb84fd3510b3a797d9add22910a38bdc661decde4845'
# Training data only. Start with the actual lane0 parent on each GPU.
SCHEDULE = {'sweep-a': (1601, 1621, 188231, 368027), 'sweep-b': (1609, 1288, 215580, 382967)}
WEIGHTS = {'sweep-a': 'cfd03d6051d967bf1295de771451abbeb4cadf006c5f21e38e60531b2426c442',
           'sweep-b': 'f2c23ee5c181684ad1b6aa31f6dc68db865ceaf4df71554dd6ec62dee311403e'}
MEMBERS = ('deals', 'choices', 'audit')
INPUTS = {
    'sweep-a': ('cf92e7b6fe21be561bca242932a567c9eb8e577590525ee7e77568efce01fdb5',
                'c5a542b7720ed1c0a4121339e35e7715605b19799c5085ce228361ca910d38bf',
                '323c9bd0249dd63f08f37d404d2ea1f0c3609c4e40f7cdd9e751db73519786b7'),
    'sweep-b': ('504370301a87b84887b47ec0c5a7530960347046f3405807c5740e8bf0b99468',
                '4b1f8d8bc04336cf2e8ec3e94e37f12d6496accf69c8f259e5b0f24034300d37',
                'd2417669f9ab3c61035095766f94c1135d04e6599d2cfb57ce01b2023811eae2')}
ROUTES = {'sweep-a': '94be6c2d696ca31fa3f14c337e40273195045ee3550b73d69ad7fd6f65cc9dc7',
          'sweep-b': '7b2d42e96de364113fdc4b15a17160efcdf650f6b1aa40de4060f983df3fbb0c'}


def task(name, exe, parts):
    require(name in SCHEDULE and tuple(map(digest, parts)) == INPUTS[name], 'Wrong replay inputs')
    require(digest(exe.read_bytes()) == (WINDOWS if os.name == 'nt' else LINUX), 'Wrong simulator')
    audit = json.loads(parts[2])
    require(not audit['disputed'] and not audit['replayed'], 'Need the original decisions')
    return (exe.absolute(), name+'/lane0/0000', *parts)


class Dispatch:
    """The callback borrows the original decoder output and route until it returns."""
    def __init__(self, library, *, consume=None, pinned=False):
        self.index = Index(library, 432, 384)
        self.router = Router(library, pinned=pinned)
        self.consume = consume
        self.pin = sha256()
        self.sizes = Counter()
        self.calls = Counter()
        self.voluntary = self.route_bytes = 0
        self.decode_s = self.route_s = 0.

    def __call__(self, header, body):
        if not HEADER.unpack(header)[2]:
            return
        start = perf_counter()
        rows = self.index.rows(header, body)
        decoded = perf_counter()
        n = len(rows)
        route = self.router.route(body, rows) if n > 32 else None
        self.route_s += perf_counter()-decoded
        self.decode_s += decoded-start
        # Cover the complete dispatch order, descriptor positions including
        # terminal bytes, fallback decisions and every padded route entry.
        self.pin.update(header)
        self.pin.update(rows)
        self.pin.update(struct.pack('<I', int(route is not None)))
        if route is not None:
            key, inverse, plan = route
            label = 'x'.join(map(str, key))
            for tensor in (inverse, plan):
                data = memoryview(tensor.numpy())
                self.pin.update(data)
                self.route_bytes += data.nbytes
        elif n <= 32:
            label = 'narrow'
        elif bucket(n, int(rows[:, 3].max()), int(rows[:, 4].max()), compact=True) is None:
            label = 'dynamic'
        else:
            label = 'capacity'
        self.calls[label] += 1
        self.sizes[label] += n
        self.voluntary += int((rows[:, 4] > 1).sum())
        if self.consume is not None:
            self.consume(header, body, rows, route)


def replay(name, exe, parts, library, *, consume=None, pinned=False):
    original = curve_replay.check_frames
    route = Dispatch(library, consume=consume, pinned=pinned)

    def inspect(reader, *rest):
        class Stream:
            header = None

            def read(self, size):
                data = reader.read(size)
                require(len(data) == size, 'Truncated replay')
                if self.header is None:
                    self.header = data
                else:
                    route(self.header, data)
                    self.header = None
                return data
        return original(Stream(), *rest)

    with patch.object(curve_replay, 'check_frames', inspect):
        start = perf_counter()
        proof = curve_replay.replay(task(name, exe, parts))
        elapsed = perf_counter()-start
    _, calls, rows, steps = SCHEDULE[name]
    require(proof['games'] == 432 and proof['steps'] == steps and proof['rows'] == rows
            and route.calls.total() == calls and route.sizes.total() == rows, 'Wrong dispatch')
    pin = route.pin.hexdigest()
    require(pin == ROUTES[name], 'Changed actor routing')
    return dict(**proof, sha256=pin, calls=route.calls, sizes=route.sizes, voluntary=route.voluntary,
                route_bytes=route.route_bytes, elapsed_s=elapsed, route_s=route.route_s, decode_s=route.decode_s)


def export(attempt, library, destination=None):
    import published_window
    import sweep_results as sweep

    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU operator only')
    torch.set_num_threads(1)
    jobs, course, scripts = sweep._inputs(attempt)
    results, payload = {}, {}
    for job in jobs:
        name = job['name']
        files, manifest, _ = published_window.read(attempt, job)
        review = sweep._review(files, manifest, job, course, scripts)
        parent = review['training']['lane0']
        require(parent['seed'] == SCHEDULE[name][0] and parent['parent'] == WEIGHTS[name],
                'Unexpected policy or seed')
        exe = Path('.neural/actor-e1054.exe' if os.name == 'nt' else '.neural/linux-e1054/trace7-sim')
        parts = curve_replay._task(exe, name, 'lane0/0000', files)[2:]
        result = replay(name, exe, parts, library)
        marker = json.loads(files['lane0/0000.ready.json'])
        require(marker['log'][-4]['decisions'] == result['voluntary'], 'Changed voluntary count')
        results[name] = result
        payload[name] = parts
        del files
    require(tuple(results) == tuple(SCHEDULE), 'Incomplete studies')
    if destination is not None:
        root = Path('.neural').resolve(strict=True)
        require(destination.absolute().parent == root and destination.name == 'dispatch-e1112',
                'Expected a new private operator folder')
        destination.mkdir()
        for name, parts in payload.items():
            for key, raw in zip(MEMBERS, parts, strict=True):
                with (destination/(name+'-'+key+'.json')).open('xb') as f:
                    f.write(raw)
    return results


if __name__ == '__main__':
    import subprocess

    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--library', type=Path)
    cli.add_argument('--export', type=Path)
    args = cli.parse_args()
    if args.library:
        print(json.dumps(export(args.attempt, args.library, args.export), allow_nan=False))
    else:
        with TemporaryDirectory() as folder:
            subprocess.run([sys.executable, '-IB', __file__, *sys.argv[1:], '--library',
                            build(folder, prehashed=True)], check=True)
