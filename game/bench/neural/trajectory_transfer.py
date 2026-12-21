"""E1086. Compare twelve consecutive PPO steps after one AdamW momentum change.

Run trajectory_transfer.py E983_ATTEMPT on CPU with CUDA hidden. Use
the same fit batches and held games as E1075. No checkpoints are saved.
"""
import argparse
import json
from pathlib import Path
import sys
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import transfer_step as step
from dual_report import require

seat = step.seat
exposure = step.exposure


def trajectory(net, state, learning, batches, retain):
    """Recompute gradients on each updated network, attenuating only before step one."""
    params = tuple(net.parameters())
    before = seat.base.vector(params)
    opt = torch.optim.AdamW(params, lr=3e-6, fused=False, foreach=False)
    norms = []
    require(len(batches) > 1 and state['state'], 'Missing sequence or optimizer history')
    try:
        for i, batch in enumerate(batches):
            seat.measure(net, opt, batch, learning)
            require(sum(p.grad is not None for p in params) == len(state['state']), 'Gradient coverage')
            norms.append(float(torch.nn.utils.clip_grad_norm_(params, 1., error_if_nonfinite=True)))
            if i == 0:
                # The first backward depends on the parameters and fixed behavior only.
                step.restore(opt, state, retain)
                ages = {p: int(s['step']) for p, s in opt.state.items()}
            opt.step()
            require(len(opt.state) == len(ages)
                    and all(int(opt.state[p]['step']) == age+i+1 for p, age in ages.items()),
                    'Nonsequential optimizer history')
        delta = seat.base.vector(params)-before
    finally:
        seat.copy_into(params, before)
        opt.zero_grad(set_to_none=True)
    return delta, dict(steps=len(norms), clipped=sum(n > 1 for n in norms), mean_norm=np.mean(norms))


def gains(scores):
    """Return changes per million decisions. Do not let a Corp gain mask a Runner loss."""
    corp, runner = (np.asarray(scores[k]) for k in ('corp', 'runner'))
    require(corp.shape == runner.shape == (2,) and np.isfinite([corp, runner]).all(), 'Bad scores')
    return (runner+np.minimum(corp, 0.)).tolist()


def held_scores(net, learning, held, ordinary, quarter):
    ids = [g for b in held for g in exposure.targets(b)[3]]
    origin = exposure.evaluate(net, learning, held, torch.zeros_like(ordinary))
    control = exposure.evaluate(net, learning, held, ordinary, origin)
    target = float(control[:, 2].mean())
    require(target > 0, 'No ordinary policy movement')

    def evaluate(scale):
        return exposure.evaluate(net, learning, held, quarter*scale, origin)

    raw, matched, scale = step.match(evaluate, target)
    report = dict(rows=len(ids), games=len(set(ids)), scale=scale, batches=list(map(len, held)))
    for label, values in [('ordinary', control), ('quarter', raw), ('matched', matched)]:
        stats = exposure.outline(values, ids)
        report[label] = dict(kl_ratio=float(values[:, 2].mean()/target),
                             choices_micro=(1e6*np.array(stats['choice_mean'])).tolist(),
                             games_micro=(1e6*np.array(stats['game_mean'][:2])).tolist())
    return report


def probe(job, net, state, archived, seqs, learning, penalty, seed, steps, passes, *, doc, halves):
    require(len(seqs) == 288 and list(map(len, halves)) == [72, 72] and len(state['state']) == 100,
            'Expected E1075 sample and optimizer')
    rng = np.random.default_rng(seed+1063)
    for fold, indices in enumerate(halves):
        fit = [seqs[2*i+s] for i in indices for s in range(2)]
        batches = list(learning.batches(fit, 16, 1024, rng, bucket=True))[:12]
        require(len(batches) == 12 and all(len(b) == 64 for b in batches), 'Short fit')
        ordinary, first = trajectory(net, state, learning, batches, 1.)
        quarter, second = trajectory(net, state, learning, batches, .25)
        print(json.dumps(dict(job=job, fold=fold, ordinary=first, quarter=second,
                              cosine=seat.base.cosine(ordinary, quarter))), flush=True)
        changes = {'quarter': {}, 'matched': {}}
        for actor, role in enumerate(('corp', 'runner')):
            pool = [seqs[2*i+actor] for i in halves[1-fold]]
            require(all(seq.rows[0][4] == actor for seq in pool), 'Seat mismatch')
            held = list(learning.batches(pool, 16, 1024, rng, bucket=True))[:10]
            require(held and all(0 < len(b) <= 64 for b in held), 'Missing holdout')
            scores = held_scores(net, learning, held, ordinary, quarter)
            for arm in changes:
                changes[arm][role] = (np.array(scores[arm]['choices_micro'][:2])
                                      - scores['ordinary']['choices_micro'][:2])
            print(json.dumps(dict(job=job, fold=fold, role=role, **scores), allow_nan=False), flush=True)
        print(json.dumps(dict(job=job, fold=fold, net_micro={k: gains(v) for k, v in changes.items()}),
                         allow_nan=False), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--device', type=int, choices=(0, 1), help='Archived learner index')
    args = cli.parse_args()
    torch.set_num_interop_threads(1)
    with patch.object(exposure, 'probe', probe):
        exposure.run(args.attempt.absolute(), args.device)
