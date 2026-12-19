"""Reconstruct E300's two-pass link layouts and check E359 on CPU.

From game/:
python -B bench/neural/link_census.py .neural/actor-e272/segment-a --exe .neural/gap-e294/win294.exe

Count real addresses on the original padded minibatches, including repeated
tail observations. Check both directions on rotation zero's first, middle
and last minibatches per pass with seeded synthetic messages and upstream
gradients. This checks addresses and arithmetic, not learned weights or speed.
"""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

if __name__ == '__main__':
    os.environ.update(CUDA_VISIBLE_DEVICES='-1', TRACE7_POLICY_THREADS='1', OMP_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1')

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from board_adjoint import CAPTURE
from learning import Sequence, batches
import link_reduce
from native_replay import replay


def _row(raw, keep):
    data = np.frombuffer(raw, dtype='<i2')
    b, a = map(int, data[:2])
    end = 52 + 32*b
    if not 1 <= b <= 256 or a < 1 or len(data) != end + 36*a + b:
        raise ValueError('Invalid compact row')
    links = data[52:end].reshape(b, 32)[:, 20:22]

    def channel(dest):
        counts = Counter(dest)
        sends = b - counts.pop(0, 0)
        if any(not 1 <= slot <= b for slot in counts):
            raise ValueError('Cross-board link')
        # Nulls send zero to self. Count that contributor at an addressed
        # destination, but exclude it from live sends and destinations.
        peak = max((n + (dest[slot-1] == 0) for slot, n in counts.items()), default=0)
        return sends, counts.keys(), peak

    h, hosts, mh = channel(links[:, 0].tolist())
    s, servers, ms = channel(links[:, 1].tolist())
    return b, a, h, s, len(hosts), len(servers), len(hosts & servers), mh, ms, links.copy() if keep else None


def _check(rows, width, generator, counts):
    board = torch.zeros(len(rows), width, 32, dtype=torch.int32)
    links = board[..., 20:22]
    for i, row in enumerate(rows):
        links[i, :row[0]] = torch.from_numpy(row[-1])
    shape = (len(rows), width, link_reduce.WIDTH)
    for dtype in (torch.float32, torch.bfloat16):
        x = torch.randn(shape, generator=generator).to(dtype).requires_grad_()
        grad = torch.randn(shape, generator=generator).to(dtype)
        ref = link_reduce.ordinary(x, links)
        alt = link_reduce.route(x, links, counts)
        link_reduce._same(alt, ref, f'{dtype} forward')
        link_reduce._same(torch.autograd.grad(alt, x, grad)[0], torch.autograd.grad(ref, x, grad)[0],
                          f'{dtype} backward')
        counts['elements_per_direction'] += x.numel()


def measure(folder, exe):
    paths = [folder / f'{i:04d}.json' for i in range(4)]
    pin = sha256()
    for path in paths:
        checked = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
        for raw in (path.read_bytes(), path.with_suffix('.choices.json').read_bytes(),
                    json.dumps(checked, sort_keys=True).encode()):
            pin.update(sha256(raw).digest())
    if pin.hexdigest() != CAPTURE:
        raise ValueError('Expected the E300 schedules, moves and referee rows')

    totals, checks, samples = Counter(), Counter(), []
    rng, generator = np.random.default_rng(53), torch.Generator().manual_seed(359)
    peaks = dict(width=0, host=0, server=0)
    for rotation, path in enumerate(paths):
        seats = defaultdict(list)

        def observe(batch):
            for item in batch:
                seats[item['i'], item['side']].append(_row(item['row'], rotation == 0))

        audit = replay(path, exe, observe=observe)
        if len(seats) != 864 or audit['complete'] != 432 or audit['recovered']:
            raise ValueError('Incomplete E300 replay')
        totals.update(games=audit['complete'], observations=audit['rows'])
        sequences = [Sequence(seats[key], 1) for key in sorted(seats)]
        for epoch in range(2):
            for i, group in enumerate(batches(sequences, 16, 1024, rng, bucket=True)):
                rows = [s.rows[min(j, len(s.rows)-1)] for s, k in group for j in range(k, k+16)]
                b, a, h, s, dh, ds, shared, mh, ms, _ = zip(*rows)
                width, n = max(b), len(rows)
                peaks = dict(width=max(peaks['width'], width), host=max(peaks['host'], max(mh)),
                             server=max(peaks['server'], max(ms)))
                totals.update(batches=1, steps=n, board_slots=n*width, menu_slots=n*max(a),
                              host_sends=sum(h), server_sends=sum(s), host_destinations=sum(dh),
                              server_destinations=sum(ds), shared_destinations=sum(shared),
                              batches_at_most_128=int(width <= 128),
                              fallback_batches=int(max(max(mh), max(ms)) >= link_reduce.WIDE))
                if rotation == 0 and i in (0, 87, 174):
                    _check(rows, width, generator, checks)
                    samples.append(dict(epoch=epoch, batch=i, steps=n, width=width))
    if (totals['board_slots'] != 160070368 or totals['menu_slots'] != 30052784
            or len(samples) != 6 or checks['ordered'] != 12):
        raise ValueError('Changed E352 batching or skipped ordered equivalence check')
    return dict(capture=CAPTURE, totals=totals, maxima=peaks, samples=samples, cpu_checks=checks)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--exe', required=True, type=Path)
    args = parser.parse_args()
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    print(json.dumps(measure(args.folder, args.exe), indent=2))
