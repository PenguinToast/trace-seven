"""Measure block draw error on verified compact-9 trajectories before PPO.

Reconstruct the behavior in CPU FP32. This measures a local proxy for the
first update only, excluding optimizer state, clipping and later policy drift.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ppo_blocks import probabilities, priority


def capture(folder, seed):
    import torch
    from seat_grad import replay, digest, load, manual_schema, batch_rows, credit

    args = json.loads((folder / 'args.json').read_bytes())
    spec = json.loads((folder / '0000.json').read_bytes())
    checkpoint = Path(args['checkpoint'])
    if (digest(checkpoint) != args['checkpoint_sha256'] or digest(Path(args['workload'])) != args['workload_sha256']
            or args['profile'] != 'manual-compact-9-pass' or spec['games'] != 432):
        raise ValueError('Expected original compact 9-pass parent and verified workload')
    torch.set_num_threads(2)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    net, meta = load(checkpoint, manual_schema(args['runtime'], True, True, True, True,
                                              True, False, True, True), 'cpu')
    if meta['metadata']['teacher_free'] is not True:
        raise ValueError('Expected teacher-free Scratch')
    net.eval()
    ids = np.random.default_rng(seed).permutation(spec['games']).tolist()
    games = replay(folder, spec, ids, args['runtime'])
    taps = []
    hook = net.policy[-1].register_forward_pre_hook(lambda _, inputs: taps.append(inputs[0].detach()))

    @torch.no_grad()
    def record(seq, i):
        hidden = torch.zeros(1, net.width)
        seq.behavior = []
        features = []
        for start in range(0, len(seq.rows), 32):
            part = seq.rows[start:start+32]
            logits, values, _, hidden = net(*batch_rows(part, 'cpu', net.spec),
                                             hidden=hidden, compute_belief=False)
            prob = logits.softmax(1)
            h = taps.pop()
            mean = (prob[:, :, None] * h).sum(1)
            for j, row in enumerate(part):
                answer = int(row[2])
                p = float(prob[j, answer])
                features.append([i, int(row[1]), p, *(h[j, answer] - mean[j]).tolist()])
                seq.behavior.append((np.log(max(p, 1e-20)), values[j].item(), None))
        credit(seq, .8, .95)
        return np.column_stack([features, [b[1] for b in seq.behavior], seq.returns,
                                seq.advantages]).astype(np.float32)

    try:
        return [np.concatenate([record(game[side], i) for i, game in enumerate(games.values())])
                for side in (0, 1)]
    finally:
        hook.remove()


def analyze(matrix, draws=32):
    """Integrate over both possible selections in every pair, conditional on the partition."""
    x = matrix.astype(float)
    deal, actions, probability = x[:, :3].T
    value, target, advantage = x[:, -3:].T
    active = actions > 1
    # One block per 16 consecutive observations within one deal and seat.
    starts, sizes = np.unique(deal, return_index=True, return_counts=True)[1:]
    if np.any(np.diff(deal) < 0) or len(starts) != 432:
        raise ValueError('Unexpected deal order')
    heads = np.concatenate([np.arange(i, i+n, 16) for i, n in zip(starts, sizes, strict=True)])
    left = np.concatenate([np.cumsum(part[::-1])[::-1] for part in np.split(active, starts[1:])])

    def total(values):
        return np.add.reduceat(values, heads, axis=0)

    scores = np.sqrt(total(priority(advantage, np.log(probability.clip(1e-20)), value, target, active)))
    # The final shared policy projection has one parameter per hidden feature.
    gradient = total(x[:, 3:-3] * (advantage * active)[:, None])
    early = total((left >= 80) & active)
    late = total((left <= 10) & active)
    counts = total(active)
    terms = []
    for seed in range(draws):
        order = np.random.default_rng(seed).permutation(len(scores))
        selected = np.ones(len(scores))
        uniform = weighted = 0.
        for i in range(0, len(order), 64):
            group = order[i:i+64]
            lo, hi, p, _ = probabilities(scores[group], 'priority')
            a, b = group[lo], group[hi]
            selected[a], selected[b] = p, 1-p
            # Var(g_i / p_i) for a single winner in a mutually exclusive pair.
            # Includes cancellation within each block and across the two alternatives.
            ratio = np.sqrt((1-p)/p)[:, None]
            uniform += np.sum((gradient[a] - gradient[b])**2)
            weighted += np.sum((ratio*gradient[a] - gradient[b]/ratio)**2)
        if min(uniform, early.sum(), late.sum()) <= 0:
            raise ValueError('Degenerate score sample')
        terms.append([weighted/uniform, *(selected @ pop/pop.sum() for pop in (counts, early, late))])
    means = np.mean(terms, axis=0)
    return dict(games=len(starts), steps=len(x), blocks=len(heads), decisions=int(counts.sum()),
                early=int(early.sum()), late=int(late.sum()), mse_ratio=means[0],
                choice_fraction=means[1], early_fraction=means[2], late_fraction=means[3],
                matrix_sha256=sha256(matrix.tobytes()).hexdigest())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    args = parser.parse_args()
    os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    data = capture(args.folder, 17)
    print(json.dumps({k: analyze(v) for k, v in zip(('corp', 'runner'), data)}, indent=2, allow_nan=False))
