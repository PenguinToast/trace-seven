"""E670. Compare seat exposure before and after pairing adjacent full PPO chunks.

From game/ run python -IB bench/neural/paired_exposure.py .neural/batches-e519
with the CPU training Python. No new trajectories or weight updates.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from numbers import Integral
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require


def starts(sizes, full=64):
    """First chunk indices for non-overlapping pairs in a single PPO pass."""
    require(isinstance(full, Integral) and not isinstance(full, bool) and full > 0, 'Invalid full size')
    pairs = set()
    waiting = False
    for i, size in enumerate(sizes):
        require(isinstance(size, Integral) and not isinstance(size, bool) and 0 < size <= full,
                'Invalid chunk size')
        if waiting and size == full:
            pairs.add(i-1)
            waiting = False
        else:
            waiting = size == full
    return frozenset(pairs)


# Each E519 file holds two-seat frame sizes and a single audited first-update marker.
PINS = {
    'curve-a-0': 'b5b544c973555e18d5a3a6d61594ce505d6acbc5b0c757d2305b1170d3cd904a',
    'curve-a-1': 'f9ea69bf0986ecde025c25837e6e7e661560840f8ffebafa67ece3fe71ca22c5',
    'curve-b-0': '2092adf586acb201b51d309c907611e68cfb774c958a7f8697697ac9c2b50825',
    'curve-b-1': 'c9d73d0daece441210469842371d2d054bcd5540e33cf0c3ff21d858da2e7926',
    'ppo-428-a-0': '3d7a5f8677dd81ff6e09aafe08133797c471b429e8b4c59435f4f8121f4cf05d',
    'ppo-428-a-1': 'aa051e9f6986309104e5101bb151959182449cbe80ea6f828f3f67753f69ea8f',
    'ppo-428-b-0': '29d97519a0c19e3b5abe24faa0acc2fb2195b151ab1c137435f9d6359022611b',
    'ppo-428-b-1': 'e7d4d261e54e5c920920a0c105224f1d9223d83b37510a6d01ddaa91f4d47785',
}


def exposure(groups, ref):
    import batch_exposure as source
    info = source.features(groups)
    # Reuse E519's checks of block coverage, padding, real rows and voluntary choices.
    original = source.summarize(groups, info, ref, 'original')
    sizes = list(map(len, groups))
    pairs = sorted(starts(sizes))
    n = original['batches']
    require(n == sizes.count(64) and len(pairs) == n//2, 'Unexpected full chunks')
    # Runner blocks, all voluntary choices, Runner voluntary choices.
    counts = np.array([np.sum([info[id(b)][1:4] for b in g], axis=0) for g in groups[:n]])
    target = counts[:, 2].sum() / counts[:, 1].sum()
    runner = counts[:, 2]/counts[:, 1]
    paired = counts[pairs] + counts[np.add(pairs, 1)]

    def measures(rows, width, weighted):
        dominant = np.maximum(rows[:, 0], width-rows[:, 0]) > .9*width
        share = rows[:, 2]/rows[:, 1]
        return np.column_stack((dominant, (share-target)**2, (weighted-target)**2))

    # Equal averaging of two loss gradients weights the two chunk means equally.
    means = (runner[pairs] + runner[np.add(pairs, 1)]) / 2
    return (measures(counts, 64, runner), measures(paired, 128, means),
            len(sizes)-n, ref['choices'])


def summary(rows):
    rms = 100*np.sqrt(rows[:, 1:].mean(axis=0))
    return dict(units=len(rows), one_seat=int(rows[:, 0].sum()),
                pooled_choices_rms_pp=rms[0], equal_chunks_rms_pp=rms[1])


def report(folder):
    from batch_exposure import unpack
    from update_transfer import JOBS, ORDERED, SOURCES
    result = {}
    for name, jobs, expected in (('E428', ORDERED, (1372, 552, 1194104)),
                                 ('E398', SOURCES['cloud-curve-e398'], (1370, 544, 1190300))):
        passes = []
        for job in jobs:
            for lane in range(2):
                key = f'{job}-{lane}'
                bits = (folder/(key+'.npz')).read_bytes()
                require(sha256(bits).hexdigest() == PINS[key], 'Changed E519 capture')
                with np.load(BytesIO(bits), allow_pickle=False) as data:
                    require(data['archive'].item() == JOBS[job], 'Wrong source archive')
                    marker = json.loads(data['marker'].item())
                    passes.extend(exposure(groups, ref) for groups, ref in unpack(data['rows'], marker))
        before, pairs, tails, choices = zip(*passes, strict=True)
        a, b = summary(np.concatenate(before)), summary(np.concatenate(pairs))
        require(len(passes) == 8 and (a['units'], a['one_seat'], sum(choices)) == expected,
                'Changed E519 coverage')
        steps = a['units'] + sum(tails)
        result[name] = dict(passes=len(passes), choices_both_passes=sum(choices),
                            full_chunks=a, full_pairs=b, partial_singles=sum(tails),
                            full_singles=a['units']-2*b['units'], original_steps=steps,
                            paired_steps=steps-b['units'])
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False, indent=2))
