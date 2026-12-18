"""Frozen shared PPO gradients on the next E195c Scratch deals after E207.

From game/ with CUDA_VISIBLE_DEVICES=-1, run
python -B bench/neural/critic_focus.py --games 32 --runtime BUN

Round zero is an audited CPU collection, not a training run. Replay each
accepted action with the TS referee. Reconstruct FP32 seat histories, then
apply the native trial loss and batching to just this sample, without any
optimizer steps. Halves alternate whole deals in the seeded permutation.
Gradients are contributions to the mean logical minibatch gradient before
clipping. Recurrent dependencies remain intact inside a 16-step block.
"""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from full_grad import cosine
from learning import batches
from model import load
from native import SEATS, manual_schema
from panel import digest
from seat_grad import alignment, counts, losses, reconstruct, replay, trunk


SOURCE = Path('.neural/coverage-e195c/scratch')
PARENT = Path('.neural/input-e195/v9-pass.pt')
PINS = {
    PARENT: 'c26d8b10ffd87323ff459cd5ffacb606b8be16a99656d158e277d374e79d32ea',
    SOURCE / '0000.json': 'cc6267147738788ab228d0e3b7cb903080ecddc9671f7e86e258f58538e4205c',
    SOURCE / '0000.choices.json': 'd8ba8d5b551e1a65e2a7e1092598a60aa3b081e3fb84a54431281b164ba09ab4',
    SOURCE / '0000.audit.json': '8cea5e1fc11eb1cb00a35e67ae07c5042a09fb61b72b01ba145b2018f0e4661d',
}
LENGTH, BATCH, ENTROPY, KL = 16, 1024, .003, .2
LIMIT, WEIGHT = .99, .25


def frozen_masks(net, sequences, length):
    """Flag from the pre-action distribution alone. Never use the sampled action."""
    masks = {}
    net.eval()
    for seq in sequences:
        maxima = []
        with net.register_forward_hook(
                lambda _m, _x, out: maxima.append(out[0].softmax(1).amax(1))):
            reconstruct(net, seq, length)
        p = torch.cat(maxima)
        if len(p) != len(seq.rows) or not torch.isfinite(p).all():
            raise ValueError('Incomplete behavior policy')
        masks[id(seq)] = p > LIMIT
    return masks


def split_losses(net, blocks, length, denominator, masks):
    """Partition *output derivatives* of seat_grad.losses, before propagating
    through the recurrent trunk. The returned scalars are gradient proxies,
    not loss values. This keeps the original PPO masks and denominators.
    """
    quiet = torch.zeros(len(blocks), length, dtype=torch.bool)
    for i, (seq, start) in enumerate(blocks):
        m = masks[id(seq)][start:start+length]
        quiet[i, :len(m)] = m
    outputs = []
    with net.register_forward_hook(lambda _m, _x, out: outputs.append(out[:2])):
        main, other, value, mechanics = losses(net, blocks, length, denominator, ENTROPY, KL)
    (logits, values), = outputs
    dp, dv = torch.autograd.grad(main + other + value, (logits, values), retain_graph=True)
    policy = (dp * logits.masked_fill(~logits.isfinite(), 0.)).sum(1)
    critic = dv * values
    low = quiet.flatten()
    return policy[low].sum(), policy[~low].sum(), critic[low].sum(), critic[~low].sum(), mechanics


def measure(net, games, ids, *, length=LENGTH, batch=BATCH, micro=4):
    """Keep both seats of a deal together for splitting, not for SGD batching."""
    halves = {i: k % 2 for k, i in enumerate(ids)}
    seqs, key = [], {}
    for i, pair in sorted(games.items()):
        for side, seq in enumerate(pair):
            if not seq.rows or any(r[4] != side for r in seq.rows):
                raise ValueError('Mixed seat history')
            key[id(seq)] = side, halves[i]
            seqs.append(seq)
    masks = frozen_masks(net, seqs, length)
    net.train()
    # seat_grad.trunk also contains the actor/mechanics-only move readout.
    private = set(net.readout.parameters())
    params = [p for p in trunk(net) if p not in private]
    g = torch.zeros(2, 2, 5, sum(p.numel() for p in params))
    totals = np.zeros((2, 2, 3), dtype=int)
    for seq in seqs:
        forced = sum(int(r[1]) == 1 for r in seq.rows)
        quiet = int(masks[id(seq)].sum())
        totals[key[id(seq)]] += [forced, quiet - forced, len(seq.rows) - quiet]
    widths = []
    for blocks in batches(seqs, length, batch, np.random.default_rng(251), bucket=True):
        denom = counts(blocks, length)
        widths.append(int(denom[1]))
        groups = defaultdict(list)
        for block in blocks:
            groups[key[id(block[0])]].append(block)
        for group, parts in groups.items():
            for start in range(0, len(parts), micro):
                terms = split_losses(net, parts[start:start+micro], length, denom, masks)
                for j, term in enumerate(terms):
                    grad = torch.autograd.grad(term, params, retain_graph=j+1 < len(terms))
                    g[group][j] += torch.cat([t.flatten() for t in grad])
    if not torch.isfinite(g).all() or sum(widths) != totals.sum():
        raise ValueError('Nonfinite or incomplete gradient')
    return g.div_(len(widths)), totals, widths


def describe(g, totals):
    actor_low, actor_other, quiet, other, mechanics = g.unbind(2)
    actor, control = actor_low + actor_other, quiet + other
    # Preserve total raw weight separately per seat across the rollout,
    # never by half, game or batch. Padding contributes no weight.
    rows = totals.sum(axis=1)
    scale = torch.tensor(rows.sum(1) / (rows[:, 2] + WEIGHT * rows[:, :2].sum(1)), dtype=g.dtype)
    focused = (WEIGHT * quiet + other) * scale[:, None, None]
    components = dict(actor=actor, actor_quiet=actor_low, actor_other=actor_other,
                      critic_quiet=quiet, critic_other=other, control=control, focused=focused,
                      mechanics=mechanics, total=actor + control + mechanics,
                      total_focused=actor + focused + mechanics)

    def angles(x, y):
        return dict(all=cosine(x.sum(0), y.sum(0)),
                    disjoint=[cosine(x[i], y[1-i]) for i in (0, 1)])

    result = {}
    for i, name in enumerate((*SEATS, 'both')):
        parts = {k: v[i] if i < 2 else v.sum(0) for k, v in components.items()}
        result[name] = dict(
            norms={k: float(x.sum(0).norm()) for k, x in parts.items()},
            actor_vs={k: angles(parts['actor'], parts[k]) for k in
                      ('critic_quiet', 'critic_other', 'control', 'focused', 'total', 'total_focused')},
            actor_vs_joint={k: angles(parts['actor'], components[k].sum(0))
                            for k in ('control', 'focused', 'total', 'total_focused')},
            quiet_other=angles(parts['critic_quiet'], parts['critic_other']),
            control_focused=angles(parts['control'], parts['focused']))
    return dict(seats=SEATS, order=['forced', 'near', 'other'], counts=totals.tolist(),
                other_weights=scale.tolist(), by_seat=result,
                alignment={k: alignment(x) for k, x in components.items()})


def run(n, runtime):
    if n % 2 or not 2 <= n <= 320:
        raise ValueError('Use an even number of games after the first 112')
    for path, sha in PINS.items():
        if digest(path) != sha:
            raise ValueError(f'Changed E195c input: {path.name}')
    spec = json.loads((SOURCE / '0000.json').read_bytes())
    schema = manual_schema(runtime, True, True, True, True, True, False, True, True)
    net, state = load(PARENT, schema, 'cpu')
    if state['metadata'].get('teacher_free') is not True or net.effects is None:
        raise ValueError('Expected teacher-free Scratch with mechanics')
    ids = np.random.default_rng(17).permutation(spec['games'])[112:112+n].tolist()
    games = replay(SOURCE, spec, ids, runtime)
    g, totals, widths = measure(net, games, ids)
    return dict(games=n, halves=[ids[::2], ids[1::2]], seed=spec['seed'], schema=schema['profile'],
                config=net.config, precision='CPU FP32', torch=torch.__version__, numpy=np.__version__,
                sha256={p.as_posix(): h for p, h in PINS.items()},
                source={f: digest(Path(__file__).with_name(f)) for f in
                        ('critic_focus.py', 'seat_grad.py', 'model.py', 'learning.py')},
                batch=BATCH, real_rows=widths, length=LENGTH, shuffle=251, bucket=True,
                entropy=ENTROPY, kl=KL, quiet_max_probability_above=LIMIT, relative_weight=WEIGHT,
                parameters=g.shape[-1], **describe(g, totals))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--games', type=int, default=32)
    parser.add_argument('--runtime', required=True)
    args = parser.parse_args()
    torch.set_num_threads(2)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    print(json.dumps(run(args.games, args.runtime), allow_nan=False, indent=2))
