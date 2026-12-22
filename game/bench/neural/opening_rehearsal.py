"""E1350. Test dense two-round credit in the real packed learner.

Run opening_rehearsal.py in E1342's CPU environment. No extra simulations.
Use fixed weights to compare with the E1347 gradient scale.
"""
from functools import partial
from hashlib import sha256
import json
import os
from pathlib import Path
from random import Random
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import encoder_graph
import fork_batch
import fork_grouped as grouped
import opening_advantage
import ppo_graph

pilot = grouped.pilot


def inspect_rollout(net, sequences):
    library = grouped.streaming_resident.LIBRARY.resolve(strict=True)
    require(pilot.base.pin(library) == grouped.stream_epoch.LIBRARIES['cpu'], 'Changed CPU library')
    encoder = grouped.deployment_encoder()
    opt = torch.optim.AdamW(net.requires_grad_(True).train().parameters(), lr=3e-6)
    cfg = SimpleNamespace(length=16, bf16=False, entropy=.003, kl_penalty=.2, mechanics_weight=.2)
    blocks = [(s, k) for s in sequences for k in range(0, len(s.rows), 16)]
    Random(1347).shuffle(blocks)
    saved = [(s.advantages.copy(), s.returns.copy()) for s in sequences]
    reference, output = [], {}
    for arm in ('ordinary', 'opening', 'main'):
        for s, (advantages, _) in zip(sequences, saved, strict=True):
            s.advantages = advantages.copy()
        roots = 0 if arm == 'ordinary' else opening_advantage.apply(sequences, 2, arm, share=.25)
        require(all(np.array_equal(s.returns, r) and (s.rows[0][4] or np.array_equal(s.advantages, a))
                    for s, (a, r) in zip(sequences, saved, strict=True)), 'Changed Corp or critic')
        layout = grouped.streaming_resident.stage(sequences, net.spec, 'cpu', library)
        cache = layout.cache
        expected = torch.from_numpy(np.concatenate([s.advantages for s in sequences]))
        require(torch.equal(cache.targets[:, 3], expected), 'Changed packed actor labels')
        difference = magnitude = 0.
        changed = 0
        for index, start in enumerate(range(0, len(blocks), 64)):
            part = blocks[start:start+64]
            ids = [cache.index[id(s), offset] for s, offset in part]
            shape = (*map(int, layout.widths[ids].max(0)), max(cache.shapes[i][1] for i in ids))
            batch = encoder_graph.Batch(layout, torch.tensor(ids), shape)
            with (patch.object(encoder_graph, 'encoder_pack', encoder),
                  patch.object(net, 'forward', partial(batch.forward, net))):
                totals = encoder_graph.compute(net, opt, batch, part, cfg, ppo_graph.CHANGES)
            gradient = torch.cat([p.grad.detach().flatten() for p in net.parameters() if p.grad is not None])
            require(torch.isfinite(totals).all() and torch.isfinite(gradient).all(), 'Invalid update')
            non_actor = torch.cat((totals[:2], totals[3:]))
            if arm == 'ordinary':
                reference.append((gradient, non_actor))
            g, rest = reference[index]
            require(torch.equal(non_actor, rest), 'Different non-actor loss')
            changed += int(not torch.equal(gradient, g))
            difference += float((gradient-g).square().sum())
            magnitude += float(g.square().sum())
        output[arm] = dict(roots=roots, batches=changed, relative_norm=(difference/magnitude)**.5)
        print(arm, output[arm], flush=True)
    require(output['main']['roots'] == 870 and 12 < output['opening']['roots'] < 870
            and output['ordinary']['batches'] == 0 < output['opening']['batches'] <= output['main']['batches'],
            'Unexpected opening coverage')
    return output


def primary():
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1342)
    torch.set_num_threads(1)
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    net, stamp, spec, _, _ = pilot.trial.load(0)
    spec.update(games=pilot.N, parallel=pilot.N, pairs=spec['pairs'][:pilot.N])
    capture = fork_batch.Capture(pilot.N)
    with TemporaryDirectory() as tmp:
        work = Path(tmp)/'work.json'
        pilot.base.save(work, spec)
        live = pilot.rollout(net, work, spec['seed'], record=capture.append)
    require(sha256(json.dumps(live['digests']).encode()).hexdigest() == grouped.epoch.LIVE
            and pilot.base.pin(pilot.base.source.EXE) == stamp['actor'], 'Changed primary games')
    capture.credit(live)
    return net, stamp, capture.sequences


def run():
    net, _, sequences = primary()
    return inspect_rollout(net, sequences)


if __name__ == '__main__':
    run()
