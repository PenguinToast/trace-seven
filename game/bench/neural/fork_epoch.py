"""E1342. Two complete CPU PPO passes from one audited rollout in four arms.

Run fork_epoch.py EXE SHA256 with CUDA hidden, one BLAS thread and pinned
Bun. A technical rehearsal, with fresh optimizer state and no saved model.
"""
from argparse import ArgumentParser
from copy import deepcopy
from hashlib import sha256
import json
import os
from pathlib import Path
from random import Random
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_batch
import fork_rehearsal as pilot
import fork_update as learner

LIVE = 'f5dbf5376dd36bf9caceebe9793873dd1994750887a360027537d4efd06359f4'
ARMS = ('ordinary', 'empty', 'single', 'paired')


def digest(module):
    h = sha256()
    for p in module.parameters():
        h.update(p.detach().contiguous().numpy())
    return h.hexdigest()


def train(net, sequences, selected):
    staged = learner.stage(sequences, selected)
    empty = learner.stage(sequences, [])
    require(int(staged.rows[:, 0].count_nonzero()) == len(selected) > 0, 'Wrong fork count')
    blocks = [(seq, t) for seq in sequences for t in range(0, len(seq.rows), learner.LENGTH)]
    rng = Random(1342)
    # The first batch exercises every changed row from the same parameters.
    roots = {(id(seq), k//learner.LENGTH) for seq, k, _, _ in selected}
    rng.shuffle(blocks)
    blocks.sort(key=lambda x: (id(x[0]), x[1]//learner.LENGTH) not in roots)
    second = blocks.copy()
    rng.shuffle(second)
    width = 24
    require(len(roots) <= width, 'Too many roots for first comparison')
    result, initial = {}, {}
    for mode in ARMS:
        t = perf_counter()
        model = deepcopy(net).requires_grad_(True).train()
        opt = torch.optim.AdamW(model.parameters(), lr=3e-6)
        data = empty if mode == 'empty' else staged
        update = learner.make_update(data, 'paired' if mode == 'empty' else mode)
        steps, total, seen = 0, 0, 0
        for order in (blocks, second):
            for offset in range(0, len(order), width):
                part = order[offset:offset+width]
                seen += int(data.host(part)[:, 0].count_nonzero())
                metrics = update(model, opt, part, learner.LENGTH, True, False, bonus=.003,
                                 kl_penalty=.2, beliefs=False, backward_only=True, mechanics_weight=.2)
                require(torch.isfinite(metrics).all(), 'Non-finite learner total')
                if steps == 0:
                    initial[mode] = metrics.tolist()
                    if mode == 'ordinary':
                        first = [p.grad.detach().clone() if p.grad is not None else None
                                 for p in model.parameters()]
                    elif mode == 'empty':
                        require(all((a is None and p.grad is None) or
                                    (a is not None and p.grad is not None and torch.equal(a, p.grad))
                                    for a, p in zip(first, model.parameters(), strict=True)),
                                'Unselected gradient changed')
                torch.nn.utils.clip_grad_norm_(model.parameters(), 1., error_if_nonfinite=True)
                opt.step()
                total += int(metrics[3])
                steps += 1
        require(total == 2*len(staged.rows) and seen == (0 if mode == 'empty' else 2*len(selected)),
                'Missing or duplicated decisions')
        result[mode] = dict(steps=steps, rows=total, digest=digest(model))
        print('learned', mode, steps, total, round(perf_counter()-t, 2), flush=True)
    require(result['ordinary'] == result['empty'] and initial['ordinary'] == initial['empty']
            and len({r['digest'] for r in result.values()}) == 3, 'Changed control or identical treatments')
    require(len({tuple(x[:2]+x[3:]) for x in initial.values()}) == 1
            and len({x[2] for x in initial.values()}) == 3, 'Unexpected non-actor change or missing effect')
    return dict(arms=result, initial_actor={k: v[2] for k, v in initial.items()})


def run(exe, pin):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and pilot.base.pin(exe) == pin, 'Expected CPU and pinned short-branch executable')
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1342)
    torch.set_num_threads(1)
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    net, stamp, spec, _, _ = pilot.trial.load(0)
    n = pilot.N
    spec.update(games=n, parallel=n, pairs=spec['pairs'][:n])
    with TemporaryDirectory() as tmp:
        work = Path(tmp)/'work.json'
        pilot.base.save(work, spec)
        histories, selected, stats, live, cuts = fork_batch.collect(net, exe, work, spec['seed'])
    require(sha256(json.dumps(live).encode()).hexdigest() == LIVE and len(selected) == n
            and pilot.base.pin(exe) == pin and pilot.base.pin(pilot.base.source.EXE) == stamp['actor'],
            'Changed original rollout or executable')
    stats['cuts'] = sha256(json.dumps(cuts, sort_keys=True).encode()).hexdigest()
    print('verified', stats, flush=True)
    return dict(rollout=stats, **train(net, histories, selected))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    cli.add_argument('pin')
    print(json.dumps(run(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
