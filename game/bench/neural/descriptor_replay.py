"""E849. Exercise the patched blocking actor on E825 tapes without a GPU.

Use descriptor_replay.py a and b from game/. Fixed scores force the archived
actions. Keep normal sampling, indexed decoding, observation hashing, credit
and CPU staging. Never load a checkpoint or run an optimizer.
"""
from collections import Counter, defaultdict
import argparse
import json
from pathlib import Path
import random
import sys
import tarfile
from time import perf_counter
from types import ModuleType
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from compact_packet import Hook
from descriptor_carry import Update
from descriptor_overlay import PREFIX, inject
from descriptor_stage import EXE, INDEX, PINS, ROLLOUT, ROOT, SPEC, checked, fingerprint
import native
from native_replay import replay
import stock_upload
from stream_fixture import require
import streaming_resident as stream


def worker():
    module = ModuleType('arena')
    with tarfile.open('.neural/cloud-stream-e844/inputs.tar.gz') as files:
        # inject() checks the exact trusted input digest before compiling.
        code = inject(files.extractfile(PREFIX+'arena.py').read())
    exec(compile(code, 'arena.py', 'exec'), vars(module))
    return module


def trial(arena, arm, carry):
    path = ROOT/(arm+'-graph')/'0000.json'
    _, moves, audit = (json.loads(checked(path.with_suffix(ext), pin))
                       for ext, pin in zip(('.json', '.choices.json', '.audit.json'), PINS[arm], strict=True))
    primary, update = stock_upload.Primary(INDEX), Update(carry)
    streams = defaultdict(lambda: random.Random(38))
    pending, stats = {}, Counter()
    synthetic = np.random.default_rng(8)

    class Driver(primary.driver(native.Driver)):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, **dict(kwargs, defer_hashes=True))

    class Frozen:
        def step(self, batch, *, bf16):
            n, _, width = primary.consume(batch)
            logits = torch.full((n, width), -torch.inf)
            logits[torch.arange(n), choices] = 0.
            values = torch.from_numpy(synthetic.uniform(-1, 0, (n, 193)).astype(np.float32))
            return logits, values[:, 0], values[:, 1:], perf_counter()

    choices = []

    def observe(batch):
        driver = primary.hook.driver
        choices[:] = [moves[i][len(driver.trace[i])] for i, _ in driver.pending]
        answers = arena._decide(batch, {'net': None}, Frozen(), pending, streams, True,
                                stats, True, 1., packed_rollout=True, drain_hashes=driver.drain_hashes)
        require(answers == choices, 'Changed decisions')

    def cpu(index, driver, *, pinned):
        return Hook(index, driver, pinned=False)

    with (patch.dict(sys.modules, arena=arena), patch.object(native, 'Driver', Driver),
          patch.object(stock_upload, 'Hook', cpu), update.collect()):
        evidence = replay(path, EXE, observe=observe)
    require(evidence['complete'] == 432 and not evidence['recovered']
            and evidence['rows'] == primary.rows == stats['neural_steps']
            and primary.frames == stats['batches'], 'Incomplete independent evidence')
    results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
               for r in audit['checked']]
    for (i, side), trajectory in pending.items():
        trajectory[-1][0][3] = 1 if results[i]['winner'] == side else -1
    seqs, _, rollout, behavior, n, _ = native._prepare_credit(
        results, [pending[k] for k in sorted(pending)], 432, False, None)
    require(rollout.hexdigest() == ROLLOUT[arm], 'Changed original rollout')
    layout = update.stage(stream.stage, seqs, SPEC, 'cpu', stream.LIBRARY)
    proof = dict(arm=arm, decisions=n, rows=primary.rows, frames=primary.frames,
                 rollout=rollout.hexdigest(), behavior=behavior.hexdigest(), tables=fingerprint(layout))
    require(update.staged and update.storage is None and update.receipt == dict(
        carry=carry, fallback=False, rows=primary.rows if carry else 0, frames=primary.frames if carry else 0),
        'Wrong retained-frame proof')
    print(json.dumps(dict(proof, **{'stage': update.receipt})), flush=True)
    return proof


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('arm', choices=('a', 'b'))
    args = parser.parse_args()
    torch.set_num_threads(1)
    checked(EXE, '3b109a0b476112e5e73bb9a7be0b22d40ee153f16ab65ff8f85fee77d051f383')
    checked(stream.LIBRARY, 'a8efb3d47952ea4c9c9920dd8ea3ee4f799ee5f7907ad838d59bbf9f74eef880')
    module = worker()
    require(trial(module, args.arm, False) == trial(module, args.arm, True), 'Changed streamed PPO input')
