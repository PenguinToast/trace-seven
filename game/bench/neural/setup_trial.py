"""E1428. Test setup credit in the recurrent learner, including two real PPO passes.

From operator game/ use setup_trial.py EXE SHA256 with E1342's CPU
environment. Keep all weights in memory. Uses the E1342 fixture only.
"""
from argparse import ArgumentParser
from copy import deepcopy
from dataclasses import replace
import json
from pathlib import Path
from random import Random
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_grouped as fixture
import fork_update
from setup_credit import stage, treatment
from span_window import _bind

WIDTH = fork_update.LENGTH
ARMS = ('root', 'live', 'paired')


def backward(net, opt, part, data):
    update = fork_update.make_update(data, 'paired')
    metrics = update(net, opt, part, WIDTH, True, False, bonus=.003, kl_penalty=.2,
                     beliefs=False, backward_only=True, mechanics_weight=.2)
    require(torch.isfinite(metrics).all(), 'Invalid recurrent update')
    return metrics


def gradient(net, opt, part, data):
    totals = backward(net, opt, part, data)
    # Undo averaging over active choices to weight each decision equally.
    return int(totals[0])*torch.cat([p.grad.detach().flatten() for p in net.parameters()
                                   if p.grad is not None])


def moments(net, arms, setups):
    """All setup moves in one game see the same later stratum draw.

    Sum gradients within that game before taking a second moment. Keep
    unrelated policy terms, value and entropy fixed by subtracting an
    identical backward pass with zero actor credit on setup moves only.
    """
    model = deepcopy(net).requires_grad_(True).train()
    opt = torch.optim.AdamW(model.parameters(), lr=3e-6)
    paired = arms['paired']
    seqs = {id(s): s for s in paired.sequences}
    extra = treatment(paired, 'extra')
    mask = (paired.rows[:, 0] > 0) & (paired.rows[:, 1] == paired.rows[:, 2])
    zero = replace(paired, rows=paired.rows.clone())
    zero.rows[mask, 5:] = 0.
    single = average = removed = error = 0.
    for record in setups:
        if not record.positions:
            continue
        seq = seqs[record.sequence]
        offsets = sorted({(pos-paired.offsets[id(seq)])//WIDTH*WIDTH for pos in record.positions})
        part = [(seq, j) for j in offsets]
        q = paired.rows[list(record.positions), 0]
        require((q == q[0]).all(), 'Different strata on the same prefix')
        q = float(q[0])
        cancel = gradient(model, opt, part, zero)
        a = gradient(model, opt, part, arms['live'])-cancel
        b = gradient(model, opt, part, extra)-cancel
        mixed = gradient(model, opt, part, paired)-cancel
        ref = q*a + (1-q)*b
        delta = float((mixed-ref).norm())/max(float(a.norm()), float(b.norm()), 1e-8)
        require(delta < 1e-4, 'Different marginal gradient')
        error = max(error, delta)
        single += float(q*a.square().sum()+(1-q)*b.square().sum())
        average += float(mixed.square().sum())
        removed += float(q*(1-q)*(a-b).square().sum())
    require(single > 0 and abs(single-average-removed) < 1e-4*single, 'Inconsistent second moments')
    return dict(single=single, averaged=average, removed=removed, fraction=removed/single, error=error)


def epochs(net, arms, setups):
    paired = arms['paired']
    blocks = [(s, t) for s in paired.sequences for t in range(0, len(s.rows), WIDTH)]
    orders = [blocks.copy(), blocks.copy()]
    rng = Random(1428)
    for order in orders:
        rng.shuffle(order)
    # Guarantee a real setup term at the initial, exactly matched parameters.
    def selected(block):
        s, t = block
        return any((pos-paired.offsets[id(s)])//WIDTH == t//WIDTH
                   for r in setups if r.sequence == id(s) for pos in r.positions)
    j = next(i for i, block in enumerate(orders[0]) if selected(block))
    orders[0][j], orders[0][0] = orders[0][0], orders[0][j]
    result, first = {}, {}
    for arm in ARMS:
        model = deepcopy(net).requires_grad_(True).train()
        opt = torch.optim.AdamW(model.parameters(), lr=3e-6)
        data = arms[arm]
        expected = set(data.rows[:, 0].nonzero().flatten().tolist())
        steps, sizes = 0, []
        for order in orders:
            observed = set()
            for offset in range(0, len(order), 24):
                part = order[offset:offset+24]
                for k in data.host(part)[:, 0].nonzero().flatten().tolist():
                    seq, start = part[k//WIDTH]
                    pos = data.offsets[id(seq)]+start+k%WIDTH
                    require(pos in expected and pos not in observed, 'Duplicated or extraneous actor label')
                    observed.add(pos)
                metrics = backward(model, opt, part, data)
                if not steps:
                    first[arm] = metrics.tolist()
                torch.nn.utils.clip_grad_norm_(model.parameters(), 1., error_if_nonfinite=True)
                opt.step()
                steps += 1
            require(observed == expected, 'Incomplete update')
            sizes.append(len(observed))
        result[arm] = dict(steps=steps, passes=sizes, digest=fixture.epoch.digest(model))
    require(len({r['digest'] for r in result.values()}) == len(ARMS)
            and len({tuple(row[:2]+row[3:]) for row in first.values()}) == 1,
            'Missing effect or changed non-actor losses')
    return result


def evaluate(net, sequences, selected):
    target = _bind(fixture.pilot.base.target, LABEL=fixture.pilot.LABEL)
    schedule = [(seq, target(0, i)) for i, seq in enumerate(sequences[1::2])]
    data, records = stage(sequences, selected, schedule)
    arms = {mode: treatment(data, mode) for mode in ARMS}
    require(torch.equal(arms['root'].rows, fork_update.stage(sequences, selected).rows),
            'Original paired treatment changed')
    result = dict(games=len(records), forks=len(selected), paired=sum(r.paired for r in records),
                  setup=sum(len(r.positions) for r in records), terminal=sum(r.terminal for r in records),
                  rows=len(data.rows), voluntary=sum(int(row[1] > 1) for seq in sequences for row in seq.rows))
    result['moment'] = moments(net, arms, records)
    print('Before optimization', json.dumps(result, sort_keys=True, allow_nan=False), flush=True)
    result['training'] = epochs(net, arms, records)
    return result


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    cli.add_argument('pin')
    print(json.dumps(fixture.run(**vars(cli.parse_args()), scorer=evaluate), sort_keys=True, allow_nan=False))
