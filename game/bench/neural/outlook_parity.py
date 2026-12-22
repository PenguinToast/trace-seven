"""E1351. Test the worker on the exact packed E1350 primary rollout.

Run outlook_parity.py in E1342's CPU environment. No extra branches.
"""
from pathlib import Path
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from opening_rehearsal import primary
import fork_grouped as grouped
import opening_advantage
import outlook_credit


def compare(cache):
    old = cache.targets.clone()
    seqs = cache.sequences
    original = [s.advantages.copy() for s in seqs]
    results = []
    for enabled in (False, True):
        start = perf_counter()
        proof = outlook_credit.labels(cache, enabled)
        elapsed = perf_counter()-start
        require(all(np.array_equal(s.advantages, a) for s, a in zip(seqs, original, strict=True))
                and torch.equal(old[:, :3], cache.targets[:, :3]), 'Contaminated control, critic or behavior')
        results.append(proof)
        print(enabled, proof, round(elapsed, 5), flush=True)
        if not enabled:
            require(torch.equal(cache.targets, old), 'Changed ordinary labels')
    count = opening_advantage.apply(seqs, 2, 'opening', .25)
    expected = torch.from_numpy(np.concatenate([seq.advantages for seq in seqs]))
    require(count == proof['roots'] == 232 and torch.equal(cache.targets[:, 3], expected)
            and all(results[0][k] == results[1][k] for k in ('live_sha256', 'blend_sha256', 'terminals')),
            'Changed E1350 reference')
    return results


def rollout():
    net, stamp, sequences = primary()
    library = grouped.streaming_resident.LIBRARY.resolve(strict=True)
    require(grouped.pilot.base.pin(library) == grouped.stream_epoch.LIBRARIES['cpu'], 'Changed CPU library')
    layout = grouped.streaming_resident.stage(sequences, net.spec, 'cpu', library)
    return net, stamp, layout


if __name__ == '__main__':
    compare(rollout()[2].cache)
