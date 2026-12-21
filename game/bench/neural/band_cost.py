"""E1140. Price grouped readout work on recorded shapes from menu_widths.py."""
import argparse
from hashlib import sha256
import io
import json
from pathlib import Path
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from band_gradients import BANDS
import menu_bands
from menu_widths import ROOT, collect, require
from ppo_frontier import macs, T, W

PINS = {'sweep-a': 'b018f730d0ffc3812511ae26127fef70b90a8ff48d70115c0da9470496dbaa06',
        'sweep-b': '7d4910691356230f838cad796f4b770f83af8481ee64721e9c0790c9d44bcc36'}


def dataset(job, replay):
    if replay:
        captured, eager = collect(job)
        dest = io.BytesIO()
        np.savez_compressed(dest, sizes=np.stack([x for n, s, x in captured]).astype(np.int16),
                            shapes=np.array([s for n, s, x in captured]),
                            eager=np.array([[n, *s, int(x.sum())] for n, s, x in eager]))
        data = dest.getvalue()
    else:
        data = (ROOT/job/'widths.npz').read_bytes()
    require(sha256(data).hexdigest() == PINS[job], 'Changed width evidence')
    with np.load(io.BytesIO(data), allow_pickle=False) as arrays:
        return {k: arrays[k] for k in ('eager', 'sizes', 'shapes')}


def score(data, fit):
    saved = original = operations = maps = fallback = 0
    for n, p, o, e, a, _ in data['eager'].tolist():
        operations += macs(n, (p, o, e, a))
        original += n*16*a
    timing = 0.
    summary = []
    for key, bands in BANDS.items():
        sizes = data['sizes'][(data['shapes'] == key).all(1)]
        if fit:
            require(menu_bands.learn(sizes, key[-1]) == bands, 'Different training-set fit')
        misses = 0
        for widths in sizes:
            dense = len(widths)*key[-1]
            original += dense
            operations += macs(64, key)
            begin = perf_counter()
            out = menu_bands.routing(widths, bands)
            timing += perf_counter()-begin
            if out is None:
                misses += 1
                continue
            indices = out[len(widths):]
            counts = np.bincount(indices//key[-1], minlength=len(widths))
            require(len(indices) == menu_bands.slots(bands) and (counts >= widths).all()
                    and np.array_equal(np.sort(indices), np.flatnonzero(
                        (np.arange(key[-1]) < counts[:, None]).ravel())), 'Wrong active slots')
            saved += dense-len(indices)
            maps += out.nbytes
        fallback += misses
        summary.append(dict(shape=key, bands=bands, batches=len(sizes), overflows=misses))
    require(len(data['sizes']) == sum(v['batches'] for v in summary), 'Unknown shape')
    # 2 projections + FF expansion and contraction. Include both attention
    # contractions. The KV projection and final policy still run in full.
    avoided = saved*(10*W*W + 2*T*W)
    return dict(groups=summary, dense=original, omitted=saved, slots_fraction=saved/original,
                baseline_macs=operations, omitted_macs=avoided, forward_fraction=avoided/operations,
                route_bytes=maps, route_host_s=timing, dense_fallbacks=fallback,
                eager=len(data['eager']), captured=len(data['sizes']))


def report(replay):
    torch.set_num_threads(1)
    return {job: score(dataset(job, replay), job == 'sweep-a') for job in PINS}


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--replay', action='store_true', help='Reproduce width hashes from all four original updates')
    print(json.dumps(report(cli.parse_args().replay), sort_keys=True, allow_nan=False))
