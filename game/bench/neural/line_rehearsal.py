"""E1533. Two CPU passes on the pinned E1350 games with a fresh optimizer."""
from copy import deepcopy
from functools import partial
from hashlib import sha256
import json
from pathlib import Path
from random import Random
import sys
from types import SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_graph
import fork_epoch
import line_credit as line
import outlook_parity
import ppo_graph
from stock_gate import require
from test_line_credit import reference


def train(parent, layout, arm, encoder, first):
    cache = layout.cache
    seqs = cache.sequences
    expected, counts = reference(seqs, arm, 2089, 0)
    before = cache.targets.clone()
    proof = line.labels(cache, arm, 2089, 0)
    require(all(proof[k] == v for k, v in counts.items())
            and torch.equal(cache.targets[:, :3], before[:, :3])
            and np.array_equal(expected, cache.targets[:, 3].numpy()), 'Unexpected assignment')
    version = cache.targets._version
    model = deepcopy(parent).requires_grad_(True).train()
    opt = torch.optim.AdamW(model.parameters(), lr=3e-6)
    cfg = SimpleNamespace(length=16, bf16=False, entropy=.003, kl_penalty=.2, mechanics_weight=.2)
    rng = Random(1533)
    orders = []
    for epoch in range(2):
        blocks = [(s, k) for s in seqs for k in range(0, len(s.rows), 16)]
        rng.shuffle(blocks)
        order = []
        for start in range(0, len(blocks), 64):
            part = blocks[start:start+64]
            ids = [cache.index[id(s), k] for s, k in part]
            order.extend(ids)
            shape = (*map(int, layout.widths[ids].max(0)), max(cache.shapes[i][1] for i in ids))
            batch = encoder_graph.Batch(layout, torch.tensor(ids), shape)
            with (patch.object(encoder_graph, 'encoder_pack', encoder),
                  patch.object(model, 'forward', partial(batch.forward, model))):
                totals = encoder_graph.compute(model, opt, batch, part, cfg, ppo_graph.CHANGES)
            require(torch.isfinite(totals).all(), 'Invalid PPO loss')
            if epoch == start == 0:
                other = torch.cat((totals[:2], totals[3:]))
                grad = torch.cat([p.grad.detach().flatten() for p in model.parameters() if p.grad is not None])
                if not first:
                    first.extend([other, grad])
                require(torch.equal(other, first[0]), 'Different initial non-actor loss')
                proof['initial_relative_change'] = float((grad-first[1]).norm()/first[1].norm())
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1., error_if_nonfinite=True)
            opt.step()
        require(sorted(order) == list(range(len(cache.index))) and cache.targets._version == version,
                'Missing blocks or altered targets')
        orders.append(sha256(np.asarray(order, dtype='<i8').tobytes()).hexdigest())
    require(all(p.isfinite().all() for p in model.parameters()), 'Invalid weights')
    cache.targets.copy_(before)
    return dict(proof, passes=orders, weights=fork_epoch.digest(model))


def history(seqs):
    digest = sha256()
    for s in seqs:
        for row, (logp, value, hidden) in zip(s.rows, s.behavior, strict=True):
            digest.update(row)
            digest.update(np.asarray([logp, value], dtype='<f8'))
            digest.update(np.asarray(hidden))
        digest.update(s.advantages)
        digest.update(s.returns)
    return digest.digest()


def run():
    parent, _, layout = outlook_parity.rollout()
    encoder = outlook_parity.grouped.deployment_encoder()
    original = fork_epoch.digest(parent), history(layout.cache.sequences)
    runs, first = [], []
    for arm in line.ARMS:
        proof = train(parent, layout, arm, encoder, first)
        require(original == (fork_epoch.digest(parent), history(layout.cache.sequences)),
                'Changed source trajectories or policy')
        print(json.dumps(proof), flush=True)
        runs.append(proof)
    require(len({r['weights'] for r in runs}) == 3
            and all(r['passes'] == runs[0]['passes'] for r in runs)
            and all(all(r[k+'_sha256'] == runs[0][k+'_sha256'] for k in line.ARMS) for r in runs)
            and 0 == runs[0]['changed'] < runs[1]['changed'] < runs[2]['changed'],
            'Unmatched training or no intervention')


if __name__ == '__main__':
    run()
