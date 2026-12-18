"""Plan PPO CUDA graph shapes on action replays without a GPU or optimizer.

Fit only on the first complete iteration. Verify the later shape sequence
against all archived padding counters before scoring the frozen plan. Exact
shapes leave the operator dimensions unchanged. Padded alternatives must
be tested independently for numerical changes and wall time.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
from struct import Struct
import sys
from types import SimpleNamespace

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from learning import batches
from native import SEATS
from native_replay import replay


def unpack(folder, exe):
    cfg = json.loads((folder/'args.json').read_bytes())
    if (not cfg['resident'] or not cfg['bucket'] or cfg['iterations'] < 2 or cfg['epochs'] < 1
            or cfg.get('pack_readout') or cfg['belief_mode'] != 'none'):
        raise ValueError('Expected multiple resident iterations with standard policy readout')
    rows = [json.loads(line) for line in folder.with_suffix('.log').read_bytes().splitlines()]
    padding = [row['ppo']['padding'] for row in rows if 'ppo' in row]
    if len(padding) != cfg['iterations'] * cfg['epochs']:
        raise ValueError('Expected a full log of PPO padding')
    rng = np.random.default_rng(cfg['seed'])
    header = Struct('<hh')
    rounds = []
    length = cfg['length']
    for iteration in range(cfg['iterations']):
        path = folder/f'{iteration:04d}.json'
        games = json.loads(path.read_bytes())['games']
        data = {(i, side): SimpleNamespace(rows=[]) for i in range(games) for side in SEATS}

        def observe(batch):
            for item in batch:
                data[item['i'], item['side']].rows.append(header.unpack_from(item['row']))

        result = replay(path, exe, observe=observe)
        if result['complete'] != games or any(not s.rows for s in data.values()):
            raise ValueError(f'Incomplete replay for {path}')
        sequences = list(data.values())
        shapes = []
        for epoch in range(cfg['epochs']):
            samples = batches(sequences, length, cfg['batch'], rng, bucket=True)
            reference = padding[iteration * cfg['epochs'] + epoch]
            shapes.extend(verify(samples, length, reference))
        rounds.append(shapes)
    return rounds, (cfg['batch']//length)*length


def verify(samples, length, reference):
    actual, live = [0]*3, [0]*3
    shapes = []
    for batch in samples:
        part = [pair for seq, start in batch for pair in seq.rows[start:start+length]]
        b, a = zip(*part)
        n = length * len(batch)
        shapes.append((n, max(b), max(a)))
        for i, (allocated, used) in enumerate(((n, len(part)), (n*max(b), sum(b)), (n*max(a), sum(a)))):
            actual[i] += allocated
            live[i] += used
    for i, key in enumerate(('steps', 'board', 'actions')):
        if (actual[i], live[i]) != (reference[key]['allocated'], reference[key]['live']):
            raise ValueError(f'Shuffle or payload differs from observed PPO allocation for {key}')
    return shapes


def estimate(rounds, full, slots, board, actions):
    def bin_size(shape):
        n, b, a = shape
        return n, (b+board-1)//board*board, (a+actions-1)//actions*actions
    if min(full, slots, board, actions) < 1 or len(rounds) < 2 or not all(rounds):
        raise ValueError('Need fitting and scoring iterations and positive capacities')
    train = Counter(bin_size(s) for s in rounds[0] if s[0] == full)
    # A deterministic tie break depends only on the fit iteration.
    plan = sorted(train, key=lambda s: (-train[s], s))[:slots]
    catalogue = set(plan)
    held = [s for group in rounds[1:] for s in group]
    hits = 0
    before_b = before_a = extra_b = extra_a = 0
    for shape in held:
        n, b, a = shape
        before_b += n*b
        before_a += n*a
        key = bin_size(shape)
        if key in catalogue:
            hits += 1
            extra_b += n*(key[1]-b)
            extra_a += n*(key[2]-a)
    return dict(rounding=[board, actions], capacity=slots, plan=plan,
                fit_batches=len(rounds[0]), fit_shapes=len(train), batches=len(held),
                hits=hits, fraction=hits/len(held), board_extra=extra_b/before_b,
                action_extra=extra_a/before_a, tail_batches=sum(n != full for n, _, _ in held))


def exact_stages(rounds, full, slots):
    """Estimate shape reuse at graph boundaries of the dense linked policy.

    One slot is one exact shape for *one* module. The two cross-attention
    blocks have different parameters, as do latent self-attention and the
    recurrent context. Each needs its own capture. Keep partial batches eager.
    This is a shape ceiling, independent of strides, capture safety and cost.
    """
    if (type(full) is not int or full <= 0 or type(slots) is not int or slots <= 0
            or len(rounds) < 2 or not all(rounds)):
        raise ValueError('Expected a fit round, scoring rounds and a positive graph capacity')
    for group in rounds:
        for n, b, a in group:
            if any(type(x) is not int or x <= 0 for x in (n, b, a)) or n > full:
                raise ValueError('Invalid minibatch shape')
    held = [s for group in rounds[1:] for s in group]
    stages = {}
    for name, key in (
        ('whole', lambda n, b, a: (n, b, a)),
        ('cross', lambda n, b, a: (n, b + a)),
        ('fixed', lambda n, b, a: (n,)),
        ('readout', lambda n, b, a: (n, a)),
    ):
        fit = Counter(key(*s) for s in rounds[0] if s[0] == full)
        plan = sorted(fit, key=lambda k: (-fit[k], k))[:slots]
        selected = set(plan)
        matches = [s for s in held if key(*s) in selected]
        stages[name] = dict(plan=plan, fit_shapes=len(fit), hits=len(matches),
                            fraction=len(matches)/len(held),
                            menu_fraction=sum(n*a for n, _, a in matches)/sum(n*a for n, _, a in held))
    return dict(slots_per_module=slots, batches=len(held), tail_batches=sum(n != full for n, _, _ in held),
                stages=stages)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('lane', type=Path)
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--capacities', nargs='+', type=positive, default=[8, 16, 32])
    parser.add_argument('--exact-stages', action='store_true',
                        help='Estimate exact per-module shape coverage on the dense unpadded graph path')
    args = parser.parse_args()
    data, batch_size = unpack(args.lane, args.exe)
    for size in args.capacities:
        if args.exact_stages:
            print(json.dumps(exact_stages(data, batch_size, size), allow_nan=False))
            continue
        for b, a in ((1, 1), (4, 4), (8, 4), (8, 8), (16, 8)):
            print(json.dumps(estimate(data, batch_size, size, b, a), allow_nan=False))
