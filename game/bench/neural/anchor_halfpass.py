"""E1005. Stress one proposed half-pass refresh interval in paired CPU rollouts.

Use the E983 base learner at update 16, old teacher-free targets from its
own parent and 100 unique fresh minibatches. Evaluation never touches the
pilot gates or the confirmation field.
"""
import argparse
from copy import deepcopy
from functools import partial
import json
from pathlib import Path
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from anchor_sensitivity import run, cosine, flat_penalty, vector
from dual_report import require


def heldout(model, learning, histories):
    rows = []
    for seat in (0, 1):
        blocks = [(seq, j) for seq in histories[seat::2] for j in range(0, len(seq.rows), 16)]
        metrics = sum(learning.update(model, None, blocks[i:i+48], 16, True, False, .003, .2, beliefs=False)
                      for i in range(0, len(blocks), 48))
        n, _, policy, states, value, entropy, kl, clipped = metrics[:8].tolist()
        rows.append(dict(menus=n, surrogate=-policy/n-.003*entropy/n,
                         value_mse=value/states, behavior_kl=kl/n, clip=clipped/n))
    return rows


def paired(job, net, state, archived, seqs, learning, penalty, seed, steps, passes, *, refresh=False):
    from anchor_memory import loss
    from anchor_refresh import partitions
    require(passes == 1 and len(seqs) == 496 and 180 <= steps <= 220, 'Wrong rehearsal')
    rng = np.random.default_rng(seed)
    pool = [c for c in archived if c.deal < 4]
    rng.shuffle(pool)
    sampled = pool[:64]
    require(len(sampled) == 64, 'Short replay draw')
    other = [[c for c in archived if c.deal >= 4 and c.seat == seat] for seat in (0, 1)]
    batches = list(learning.batches(seqs[:-16], 16, 1024, rng, bucket=True))[:100]
    require(len(batches) == 100 and all(len(block) == 64 for block in batches)
            and len({(id(seq), start) for batch in batches for seq, start in batch}) == 6400,
            'Insufficient distinct fresh blocks')
    started = perf_counter()
    control = deepcopy(net)
    arms = []
    # The refresh extension reuses the original E1005 control log.
    # The untouched copy then measures displacement from starting weights.
    for learner, beta in ([(net, .03)] if refresh else [(control, 0.), (net, .03)]):
        optimizer = torch.optim.AdamW(learner.parameters(), lr=3e-6, fused=False, foreach=False)
        optimizer.load_state_dict(deepcopy(state))
        start = penalty.measure(learner, sampled)
        arms.append((learner, optimizer, beta, start))
    schedule = partitions(sampled, len(batches)) if refresh else {}
    refreshed = None

    def report(i):
        results = []
        for learner, opt, beta, cached in arms:
            actual = penalty.measure(learner, sampled)
            params = tuple(learner.parameters())
            original = flat_penalty(params, cached)
            now = flat_penalty(params, actual)
            with torch.no_grad():
                results.append(dict(beta=beta, replay=actual.cost,
                                    cosine=cosine(original, now), norm_ratio=float(now.norm()/original.norm()),
                                    old_held=[loss(learner, blocks).item() for blocks in other],
                                    fresh_held=heldout(learner, learning, seqs[-16:])))
        dif = vector(net.parameters())-vector(control.parameters())
        require((dif.norm() == 0) == (i == 0), 'Unexpected paired parameter change')
        print(json.dumps(dict(job=job, after=i, separation=float(dif.norm()), arms=results,
                              refreshed=refresh, windows={k:len(v) for k,v in schedule.items()},
                              elapsed_s=round(perf_counter()-started, 2)), allow_nan=False), flush=True)
    report(0)
    for i, blocks in enumerate(batches, 1):
        for learner, opt, beta, cached in arms:
            learning.update(learner, opt, blocks, 16, True, False, .003, .2,
                            beliefs=False, backward_only=True)
            if refresh:
                if i-1 in schedule:
                    refreshed = penalty.measure(learner, schedule[i-1])
                refreshed.add(beta)
            else:
                cached.add(beta)
            torch.nn.utils.clip_grad_norm_(learner.parameters(), 1., error_if_nonfinite=True)
            opt.step()
        if i in (8, 16, 32, 64, 100):
            report(i)
    for learner, opt, _, _ in arms:
        for idx, p in enumerate(learner.parameters()):
            if p in opt.state:
                require(opt.state[p]['step'] == state['state'][idx]['step']+100, 'Changed AdamW clock')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--device', type=int, required=True, choices=(0, 1))
    parser.add_argument('--refresh', action='store_true',
                        help='E1008. Repartition the same 64 blocks across seven shorter windows.')
    args = parser.parse_args()
    run(args.attempt, 1, args.device, games=248, probe=partial(paired, refresh=args.refresh))
