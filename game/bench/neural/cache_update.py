"""E1024. Compare the cached and ordinary stage through actual CPU AdamW steps.

Run with -IB cache_update.py E849_ATTEMPT from the Windows operator game
directory. No CUDA, checkpoint writes or live training. E854 supplies the
synthetic behavior and independent expected tables on the accepted tapes.
"""
import argparse
from functools import partial
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import credit_cache
import peak_fusion
from stream_fixture import require

PARENT = '4c375c6f48c54b151159e2387a1150b6bac0576f46bdfed8b47b578f6f4ea4d4'


def cached(sources):
    base = credit_cache.fuse(sources)
    return base | {'union_pack.rs': credit_cache.optimize(base['union_pack.rs'])}


def learn(layout, sequences, parent):
    from copy import deepcopy
    import numpy as np
    import torch
    from encoder_graph import Batch, Plan, capacity
    from types import SimpleNamespace
    from learning import batches, update
    from native import native_optimizer, check_queued_state
    from ppo_bench import state_digest

    # Apply the same address padding as a CPU rehearsal of the GPU plan.
    layout = Plan(layout, SimpleNamespace(), capture=False).layout
    net = deepcopy(parent).train()
    net.configure_indexing('padding')
    opt = native_optimizer(net, 3e-6)
    previous = state_digest(net, opt)
    rng = np.random.default_rng(1024)
    receipts = []
    for epoch in range(2):
        # Include the tail as well as full batches. Use the whole tape for
        # credit, bucket construction and shuffle, then sample the optimizer.
        chunks = list(batches(sequences, 16, 1024, rng, bucket=True))
        require(len(chunks) >= 3 and sum(map(len, chunks)) == len(layout.cache.index), 'Missing blocks')
        for pos in (0, len(chunks)//2, len(chunks)-1):
            blocks = chunks[pos]
            ids = [layout.cache.index[id(s), offset] for s, offset in blocks]
            moves = max(layout.cache.shapes[i][1] for i in ids)
            shape = (*map(int, layout.widths[ids].max(0)), int(moves))
            widths = capacity(len(ids), shape)
            if not widths or widths[3] > len(layout.cache.apos):
                widths = shape
            require(max(widths[:3]) <= len(layout.columns), 'Insufficient columns')
            batch = Batch(layout, torch.tensor(ids), widths)
            with patch.object(net, 'forward', partial(batch.forward, net)):
                scores = update(net, opt, blocks, 16, True, False, .003, .2, resident=batch)
            check_queued_state(net, opt)
            current = state_digest(net, opt)
            require(current != previous and bool(torch.isfinite(scores).all()), 'Invalid step')
            previous = current
            receipts.append(dict(epoch=epoch, pos=pos, size=len(ids), shape=widths,
                                 ids=sha256(np.asarray(ids, '<i8')).hexdigest(),
                                 scores=sha256(scores.numpy()).hexdigest(), state=current))
    return receipts


def compare(attempt, paths):
    import torch
    import completed_replay as replay
    import credit_replay
    from credit_stage import Builder, Flight
    from model import load

    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    require(not torch.cuda.is_available(), 'Expected CPU only')
    weights = Path('.neural/credit-field-e991/weights')/(PARENT+'.pt')
    require(sha256(weights.read_bytes()).hexdigest() == PARENT, 'Wrong parent')
    spec = torch.load(weights, map_location='cpu', weights_only=True)['schema']
    parent, _ = load(weights, spec, 'cpu')
    builders = [Builder(path, sha256(path.read_bytes()).hexdigest()) for path in paths]
    original = Flight.admit

    def one(builder):
        captured = []

        def retain(flight, sequences, *args, **kw):
            layout = original(flight, sequences, *args, **kw)
            captured.append((layout, sequences))
            return layout

        with patch.object(Flight, 'admit', retain):
            proof, _ = credit_replay.concurrent(replay, frames, results, gold, builder)
        require(proof == gold and len(captured) == 1, 'Wrong primary or table digest')
        return learn(*captured.pop(), parent)

    for tag, order in (('a', (0, 1)), ('b', (1, 0))):
        gold = replay.EXPECTED[tag]
        frames, results = replay.capture(attempt, tag)
        left, right = (one(builders[i]) for i in order)
        require(left == right, 'Changed PPO or optimizer state')
        print(json.dumps(dict(tape=tag, rows=gold['rows'], steps=len(left),
                              blocks=sum(r['size'] for r in left), final=left[-1]['state'],
                              digest=sha256(json.dumps(left, sort_keys=True).encode()).hexdigest())), flush=True)
        del frames, results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    args = parser.parse_args()
    env = dict(os.environ, CUDA_VISIBLE_DEVICES='-1', OPENBLAS_NUM_THREADS='1',
               OMP_NUM_THREADS='1', MKL_NUM_THREADS='1', TRACE7_POLICY_THREADS='1')
    # Release both loaded DLLs in the child before discarding the builds.
    with TemporaryDirectory(prefix='e1024-') as tmp:
        base = Path(tmp).resolve()
        control = peak_fusion.build(base/'control', True)
        with patch.object(peak_fusion, 'fuse', cached):
            trial = peak_fusion.build(base/'cached', True)
        child = """import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from cache_update import compare
compare(Path(sys.argv[2]), list(map(Path, sys.argv[3:])))"""
        subprocess.run([sys.executable, '-IB', '-u', '-c', child, peak_fusion.HERE, args.attempt.resolve(strict=True),
                        control, trial], env=env, check=True)
