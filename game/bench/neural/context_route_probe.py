"""E785. Measure the context projection on an already audited E726 opening.

From game/ run python -IB bench/neural/context_route_probe.py with CUDA hidden.
Only archived moves are replayed. FP32 CPU inference reconstructs behavior,
so this is a gradient diagnostic, not the original BF16 optimizer update.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import context_route
from learning import Sequence, batches
from model import load
from native_replay import replay
from opening_inputs import TAPE, workload
from runner_trial import plan
from seat_grad import counts, losses, reconstruct
from stream_fixture import require


SEED, GAMES, LENGTH = 785, 24, 16


def histories(schedule):
    pairs = workload()  # Pins registrations, accepted choices and independent TS audit.
    require(sha256(schedule.exe.read_bytes()).hexdigest() == schedule.exe_sha256 and len(pairs) == 432,
            'Wrong E726 simulator or deal count')
    answers = json.loads(TAPE.with_suffix('.choices.json').read_bytes())
    checked = json.loads(TAPE.with_suffix('.audit.json').read_bytes())['checked']
    # Select complete games before looking at lengths or results. Exclude the two lessons.
    ids = np.random.default_rng(SEED).choice(430, GAMES, replace=False)
    streams = {int(i): [[], []] for i in ids}

    def observe(batch):
        for item in batch:
            i = item['i']
            if i in streams:
                corp, runner = streams[i]
                row = np.frombuffer(item['row'], '<i2').copy()
                row[2] = answers[i][len(corp)+len(runner)]
                streams[i][row[4]].append(row)

    proof = replay(TAPE, schedule.exe, observe=observe)
    require(proof['complete'] == 432 and not proof['recovered'] and workload() == pairs,
            'Incomplete audited replay')
    sequences = []
    for i, pair in streams.items():
        require(sum(map(len, pair)) == len(answers[i]) and all(pair), 'Incomplete seat histories')
        for rows, side in zip(pair, ('corp', 'runner'), strict=True):
            result = 1 if checked[i]['winner'] == side else -1
            rows[-1][3] = result
            sequences.append(Sequence(rows, result))
    return sequences, dict(games=proof['complete'], steps=proof['steps'], rows=proof['rows'])


def measure(net, blocks, denominator):
    labels = torch.full((len(blocks), LENGTH), -1)
    for j, (seq, start) in enumerate(blocks):
        for k, row in enumerate(seq.rows[start:start+LENGTH]):
            if row[1] > 1:
                labels[j, k] = int(row[4])
    side = labels.flatten()
    saved = []
    with net.context.register_forward_hook(lambda _, args, x: saved.append(x)):
        main, other, critic, effects = losses(net, blocks, LENGTH, denominator, .003, .2)
    context, = saved
    actor, = torch.autograd.grad(main+other, context, retain_graph=True)
    readout, = torch.autograd.grad(main+other+effects, context, retain_graph=True)
    value, = torch.autograd.grad(critic, context)
    before = readout + value
    after = context_route.merge(readout, value, side >= 0)
    change = after - before

    def dot(a, b):
        return (a*b).sum(1)

    terms = torch.stack((dot(readout, value) < 0, dot(before, readout) < 0,
                         dot(before, actor) < 0, dot(after, actor) < 0,
                         dot(change, change), dot(value, value), dot(before, before)), dim=1)
    require(torch.isfinite(terms).all() and torch.equal(before[side < 0], after[side < 0]),
            'Nonfinite gradient or changed forced row')
    return [terms[side == i].double().numpy() for i in range(2)]


def summarize(rows):
    conflict, reversed_readout, old, new, delta, value, before = rows.sum(0)
    require(len(rows) and value > 0 and before > 0, 'Missing seat gradient')
    return dict(voluntary=len(rows), conflicts=int(conflict), readout_reversals=int(reversed_readout),
                actor_reversals_before=int(old), actor_reversals_after=int(new),
                removed_value_fraction=delta/value, relative_change_norm=(delta/before)**.5)


def report():
    schedule = plan()
    raw = schedule.parents['a'].read_bytes()
    require(sha256(raw).hexdigest() == schedule.fingerprints['a'], 'Changed Scratch parent')
    schema = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
    net, state = load(BytesIO(raw), schema, 'cpu')
    require(state['metadata']['teacher_free'] is True and schema['profile'] == 'manual-compact-9-pass'
            and net.config == dict(width=192, depth=3, mechanics=True), 'Wrong model')
    sequences, audit = histories(schedule)
    net.eval()
    for seq in sequences:
        reconstruct(net, seq, LENGTH)
    net.train()
    records = []
    for blocks in batches(sequences, LENGTH, 1024, np.random.default_rng(SEED), bucket=True):
        denominator = counts(blocks, LENGTH)
        for i in range(0, len(blocks), 8):
            records.append(measure(net, blocks[i:i+8], denominator))
    seats = {key: summarize(np.concatenate(parts))
             for key, parts in zip(('corp', 'runner'), zip(*records, strict=True), strict=True)}
    require(sum(r['voluntary'] for r in seats.values()) == sum(int(row[1] > 1) for s in sequences for row in s.rows),
            'Incomplete voluntary coverage')
    return dict(seed=SEED, replay=audit, sampled_games=GAMES, sampled_rows=sum(len(s.rows) for s in sequences),
                **seats)


if __name__ == '__main__':
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    print(json.dumps(report(), allow_nan=False))
