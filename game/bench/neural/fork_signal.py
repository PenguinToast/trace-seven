"""E1347. Measure how much one long-horizon decision changes the whole PPO gradient.

Run fork_signal.py EXE SHA256 on the E1342 operator fixture. Evaluate all
three objectives at identical frozen weights, without an optimizer step.
"""
from argparse import ArgumentParser
import json
from math import sqrt
from pathlib import Path
from random import Random
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_grouped
from fork_surrogate import main_menu
import fork_update


def horizon(seq, k):
    """Ordinary GAE weights surviving to the next two turn boundaries.

    A change in the forecast at a future voluntary decision contributes
    (1-lambda) * lambda**n, where n is the number of voluntary decisions
    strictly in between. The remaining tail has total mass lambda**n.
    A terminal earlier than the requested boundary has no such forecast.
    """
    start = int(seq.rows[k][6])
    elapsed, visits, result = 0, 0, []
    for row in seq.rows[k+1:]:
        if row[1] <= 1:
            continue
        if main_menu(row[4:52]):
            while elapsed < 2 and row[6] >= start + elapsed + 1:
                result.append(visits)
                elapsed += 1
            if elapsed == 2:
                break
        visits += 1
    return result


def compare(net, sequences, selected):
    data = fork_update.stage(sequences, selected)
    opt = torch.optim.AdamW(net.requires_grad_(True).train().parameters(), lr=3e-6)
    width = fork_update.LENGTH
    blocks = [(seq, k) for seq in sequences for k in range(0, len(seq.rows), width)]
    Random(1347).shuffle(blocks)
    totals = dict(ordinary=0., single=0., paired=0., extra=0.)
    roots, decisions, clipped = [], 0, 0
    runner = [r for s in sequences for r in s.rows if r[4] == 1 and r[1] > 1]
    histories = [horizon(s, k) for s, k, _, _ in selected]

    def gradient(part, mode):
        update = fork_update.make_update(data, mode)
        count = update(net, opt, part, width, True, False, bonus=.003, kl_penalty=.2,
                       beliefs=False, backward_only=True, mechanics_weight=.2)
        g = torch.cat([p.grad.detach().flatten() for p in net.parameters() if p.grad is not None])
        require(torch.isfinite(count).all() and torch.isfinite(g).all(), 'Invalid gradient')
        return int(count[0]), g

    for offset in range(0, len(blocks), 64):
        part = blocks[offset:offset+64]
        roots.append(int(data.host(part)[:, 0].count_nonzero()))
        n, original = gradient(part, 'ordinary')
        decisions += n
        clipped += int(original.norm() > 1)
        totals['ordinary'] += float(original.square().sum())
        if not roots[-1]:
            continue
        n1, single = gradient(part, 'single')
        n2, paired = gradient(part, 'paired')
        require(n1 == n2 == n, 'Unexpected change in denominator')
        totals['single'] += float((single-original).square().sum())
        totals['paired'] += float((paired-original).square().sum())
        totals['extra'] += float((paired-single).square().sum())

    require(sum(roots) == len(selected) and decisions == sum(int(row[1] > 1) for s in sequences
                                                             for row in s.rows), 'Lost choices')
    reference = totals.pop('ordinary')
    require(reference > 0, 'Missing ordinary gradient')
    forecast = []
    for i in range(2):
        n = np.array([h[i] for h in histories if len(h) > i])
        if len(n):
            forecast.append(dict(rounds=i+1, reached=len(n), median_decisions=float(np.median(n)),
                                 median_tail_mass=float(np.median(.8**n))))
    return dict(voluntary=decisions, runner=len(runner), runner_main=sum(int(main_menu(r[4:52])) for r in runner),
                blocks=len(blocks), roots_by_batch=roots, ordinary_over_norm_one=clipped, horizons=forecast,
                relative_norm={k: sqrt(v/reference) for k, v in totals.items()})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    cli.add_argument('pin')
    result = fork_grouped.run(**vars(cli.parse_args()), scorer=compare)
    print(json.dumps(result, sort_keys=True, allow_nan=False))
