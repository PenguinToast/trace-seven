"""E1075. Does inherited AdamW momentum help the first step on unseen decks?

Run transfer_step.py E983_ATTEMPT with CUDA_VISIBLE_DEVICES=-1. Reuse
E1063's audited game sample, registration split, minibatches and scores.
Change only the incoming first moment. This estimates local direction
quality at an update boundary, not the strength of a trained policy.
"""
import argparse
from copy import deepcopy
import json
from pathlib import Path
import sys
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exposure_transfer as exposure
from dual_report import require

seat = exposure.seat
ARMS = dict(ordinary=1., quarter=.25, clear=0.)


def restore(opt, state, retain):
    """Scale m(t-1) before AdamW consumes the same clipped g(t) in every arm."""
    require(0 <= retain <= 1, 'Invalid first moment multiplier')
    opt.load_state_dict(deepcopy(state))
    for p, s in opt.state.items():
        require(p.grad is not None and s['step'].item() > 0 and s['exp_avg'].shape == p.shape,
                'Missing current gradient or first moment')
        s['exp_avg'].mul_(retain)


def directions(net, state, learning, batches):
    params = tuple(net.parameters())
    opt = torch.optim.AdamW(params, lr=3e-6, fused=False, foreach=False)
    before = seat.base.vector(params)
    require(len(state['state']) == 100, 'Unexpected optimizer coverage')
    deltas = {name: [] for name in ARMS}
    norms = []
    try:
        for batch in batches:
            opt.load_state_dict(deepcopy(state))
            seat.measure(net, opt, batch, learning)
            require(sum(p.grad is not None for p in params) == len(state['state']), 'New gradient')
            norms.append(float(torch.nn.utils.clip_grad_norm_(params, 1., error_if_nonfinite=True)))
            for name, retain in ARMS.items():
                restore(opt, state, retain)
                opt.step()
                v = seat.base.vector(s['exp_avg_sq'] for s in opt.state.values())
                if name == 'ordinary':
                    reference = v
                require(torch.equal(v, reference), 'Second moments changed')
                deltas[name].append(seat.base.vector(params)-before)
                seat.copy_into(params, before)
    finally:
        seat.copy_into(params, before)
    mean = {name: torch.stack(parts).mean(0) for name, parts in deltas.items()}
    return mean, dict(clipped=sum(x > 1 for x in norms), mean_norm=float(np.mean(norms)),
                      cosine_clear=seat.base.cosine(mean['ordinary'], mean['clear']))


def match(evaluate, target):
    """Use full-menu KL alone to match movement, never the signs of held outcomes."""
    scale = 1.
    raw = evaluate(scale)
    values = raw
    for _ in range(4):
        kl = values[:, 2].mean()
        require(np.isfinite(kl) and kl > 0, 'No movement')
        if target is None or abs(kl/target - 1) < .001:
            return raw, values, scale
        scale *= float(np.sqrt(target/kl))
        require(.05 < scale < 100, 'Unstable KL match')
        values = evaluate(scale)
    raise ValueError('Failed to match movement')


def probe(job, net, state, archived, seqs, learning, penalty, seed, steps, passes, *, doc, halves):
    require(torch.get_num_threads() == 1 and len(seqs) == 288 and list(map(len, halves)) == [72, 72],
            'Expected E1063 split and a single CPU thread')
    rng = np.random.default_rng(seed+1063)
    for fold, indices in enumerate(halves):
        fit = [seqs[2*i+s] for i in indices for s in range(2)]
        batches = list(learning.batches(fit, 16, 1024, rng, bucket=True))[:12]
        require(len(batches) == 12 and all(len(b) == 64 for b in batches), 'Short fit')
        changes, fit_stats = directions(net, state, learning, batches)
        print(json.dumps(dict(job=job, fold=fold, fit=fit_stats)), flush=True)
        for actor, role in enumerate(('corp', 'runner')):
            pool = [seqs[2*i+actor] for i in halves[1-fold]]
            require(all(seq.rows[0][4] == actor for seq in pool), 'Seat mismatch')
            held = list(learning.batches(pool, 16, 1024, rng, bucket=True))[:10]
            require(held and all(0 < len(b) <= 64 for b in held), 'Missing holdout')
            ids = [g for b in held for g in exposure.targets(b)[3]]
            origin = exposure.evaluate(net, learning, held, torch.zeros_like(changes['ordinary']))
            trials = {}
            baseline = None
            for label, delta in changes.items():
                def evaluate(scale):
                    return exposure.evaluate(net, learning, held, delta*scale, origin)
                raw, values, scale = match(evaluate, baseline)
                if label == 'ordinary':
                    baseline = float(values[:, 2].mean())
                summary = exposure.outline(values, ids)
                trials[label] = dict(scale=scale, raw_kl=float(raw[:, 2].mean()),
                                     kl_ratio=float(values[:, 2].mean()/baseline),
                                     choices_micro=(1e6*np.array(summary['choice_mean'][:2])).tolist(),
                                     games_micro=(1e6*np.array(summary['game_mean'][:2])).tolist())
            print(json.dumps(dict(job=job, fold=fold, role=role, held_blocks=list(map(len, held)), rows=len(ids), games=summary['games'],
                                  arms=trials), allow_nan=False), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--device', type=int, choices=(0, 1), help='Archived learner index')
    args = cli.parse_args()
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    # The historical loader requests three CPU threads. Retain the one-thread cap.
    with patch.object(torch, 'set_num_threads', wraps=lambda count: None), patch.object(exposure, 'probe', probe):
        exposure.run(args.attempt.absolute(), args.device)
