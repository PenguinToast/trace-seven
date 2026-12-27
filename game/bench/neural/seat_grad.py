"""Does one seat's PPO gradient agree with the other seat's?

Replay fixed first-round compact-5/6-pass actions with the TS referee. The
archive records actions and observation hashes, not the original BF16
log-probabilities, values or recurrent states. Reconstruct those in FP32 on
CPU at the frozen pre-update weights. This is a directional diagnostic, not
the original optimizer step or an estimate of playing strength.
"""
import argparse
from collections import defaultdict
import json
import math
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import numpy as np
import torch
from torch.nn import functional as F

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive, require_script, sim_command
from learning import DEFAULT_MECHANICS_WEIGHT, Sequence, _host_batch, batches, credit, check_mechanics_weight
from model import CHANGES, HISTORY_PROFILE, TEXT_PROFILE, batch_rows, load
from native import Manual, SCRIPT, SEATS, manual_schema, schedules
from native_audit import POLICY_LIMIT, _verify
from panel import digest


def replay(folder, spec, ids, runtime):
    """Feed accepted moves in order, preserving original deal IDs even in a subset."""
    choices = json.loads((folder / '0000.choices.json').read_bytes())
    audit = json.loads((folder / '0000.audit.json').read_bytes())
    if (not audit['streamed'] or len(choices) != spec['games'] or len(audit['checked']) != spec['games']
            or not set(audit['disputed']) <= set(audit['replayed'])):
        raise ValueError('Incomplete initial audit')
    width = min(32, len(ids))
    subset = dict(spec, games=len(ids), parallel=width, ordinals=ids, pairs=[spec['pairs'][i] for i in ids])
    config = dict(version=2, parallel=width, maxSteps=POLICY_LIMIT, seed=spec['seed'])
    jobs = [dict(index=i, corp='net', runner='net') for i in ids]
    rows, results = defaultdict(list), {}
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / 'subset.json'
        path.write_text(json.dumps(subset), encoding='utf8')
        sim = Manual(path, None, reference=True, retry=ids)
        with sim(sim_command(runtime), config, jobs, None) as driver:
            while driver.remaining[0]:
                frame = driver.receive(0)
                results.update((r['i'], r) for r in frame['results'])
                answers = []
                for request in frame['batch']:
                    slot = request['i']
                    seq, k = choices[ids[slot]], len(driver.trace[slot])
                    if k >= len(seq) or type(seq[k]) is not int:
                        raise ValueError('Missing or invalid archived choice')
                    row = np.frombuffer(request['row'], dtype='<i2').copy()
                    if not 0 <= seq[k] < row[1]:
                        raise ValueError('Archived choice is no longer legal')
                    # The driver hashes unlabelled observations. Only inject
                    # the selected index into this private training copy.
                    row[2] = seq[k]
                    rows[slot, int(row[4])].append(row)
                    answers.append(seq[k])
                if answers:
                    driver.send(0, answers)
    games = {}
    for slot, i in enumerate(ids):
        result = results[slot]
        _verify(i, audit['checked'][i], result, sim.digests[slot])
        if (sim.trace[slot] != choices[i] or result['winner'] not in SEATS
                or not all(rows[slot, j] for j in (0, 1))):
            raise ValueError(f'Incomplete seat history for deal {i}')
        pair = []
        for j, seat in enumerate(SEATS):
            history = rows[slot, j]
            history[-1][3] = 1 if result['winner'] == seat else -1
            pair.append(Sequence(history, int(history[-1][3])))
        games[i] = pair
    return games


@torch.no_grad()
def reconstruct(net, seq, length):
    """Run a complete seat on its own clock. Preserve the incoming GRU state."""
    hidden = torch.zeros(1, net.width)
    seq.behavior = []
    for start in range(0, len(seq.rows), length):
        part = seq.rows[start:start+length]
        inputs = batch_rows(part, 'cpu', net.spec)
        incoming = hidden[0].numpy().copy()
        logits, values, _, hidden = net(*inputs, hidden=hidden, compute_belief=False)
        selected = logits.log_softmax(1)[torch.arange(len(part)), [int(r[2]) for r in part]]
        for i in range(len(part)):
            # _host_batch consumes memory only at the fixed block boundary.
            seq.behavior.append((float(selected[i]), float(values[i]), incoming if i == 0 else None))
    credit(seq, .8, .95)


def counts(blocks, length):
    """Denominators of learning.update for one logical (possibly padded) batch."""
    voluntary = real = following = main = 0
    for seq, start in blocks:
        part = seq.rows[start:start+length]
        real += len(part)
        following += min(length, len(seq.rows)-start-1)
        for row in part:
            if row[1] > 1:
                voluntary += 1
                main += int(row[4] == row[5] and row[7] == 2)
    return np.array([voluntary, real, following, main])


def losses(net, blocks, length, denominator, entropy_bonus, kl_penalty,
           mechanics_weight=DEFAULT_MECHANICS_WEIGHT, label_count=None):
    """Additive contributions to learning.update(..., rl=True).

    Microbatches retain the whole logical batch's denominators. Main uses the
    main_credit definition. Other includes all other voluntary windows.
    """
    inputs, hidden, targets, answer, after, effects, labels = _host_batch(
        net, blocks, length, True, label_count is not None)
    state, _, actions = inputs
    y, valid, old_logp, advantage = targets.unbind(1)
    active = valid * (actions[:, :, 1].count_nonzero(dim=1) > 1)
    choices, real, following, _ = denominator
    logits, value, belief, _, prediction = net(*inputs, hidden=hidden, selected=answer,
                                              compute_belief=labels is not None)
    logp = logits.log_softmax(1)
    selected = logp.gather(1, answer[:, None]).squeeze(1)
    entropy = -(logp.exp() * logp.masked_fill(~logp.isfinite(), 0.)).sum(1)
    log_ratio = selected - old_logp
    ratio = log_ratio.exp()
    surrogate = torch.minimum(ratio * advantage, ratio.clamp(.8, 1.2) * advantage)
    actor = (-(surrogate + entropy_bonus * entropy) + kl_penalty * (ratio - 1. - log_ratio)) * active
    main = (state[:, 0] == state[:, 1]) & (state[:, 3] == 2)
    delta = (after - state)[:, CHANGES].float().asinh()
    error = F.smooth_l1_loss(prediction, delta, reduction='none').mean(1)
    parts = (actor[main].sum() / max(1, choices),
             actor[~main].sum() / max(1, choices),
             .25 * ((value - y).square() * valid).sum() / real,
             mechanics_weight * (error * effects).sum() / max(1, following))
    if label_count is None:
        return parts
    # The logical PPO batch can contain both labelled and unlabelled seats.
    # A slice with no labels contributes zero even when another slice has many.
    auxiliary = value.sum() * 0.
    if labels is not None:
        errors = F.binary_cross_entropy_with_logits(belief, labels.clamp_min(0), reduction='none')
        auxiliary = .2 * (errors * (labels >= 0)).sum() / label_count
    return (*parts, auxiliary)


def trunk(net):
    # Include recurrent state, card representations and the choice readout.
    # Exclude entire task heads, including the disjoint final seat projections.
    return [p for k, p in net.named_parameters()
            if not k.startswith(('policy.', 'value.', 'belief.', 'effects.'))]


def gradients(net, games, halves, args, micro_blocks, *, beliefs=False, observe=None):
    """Return [seat,half,component,parameter] before clipping, Adam or any update."""
    sequences, groups = [], {}
    for i, pair in sorted(games.items()):
        for side, seq in enumerate(pair):
            if any(row[4] != side for row in seq.rows):
                raise ValueError('Mixed seat history')
            sequences.append(seq)
            groups[id(seq)] = side, halves[i]
    weight = getattr(args, 'mechanics_weight', DEFAULT_MECHANICS_WEIGHT)
    check_mechanics_weight(weight, net)
    params = trunk(net)
    grad = torch.zeros(2, 2, 4 + int(beliefs), sum(p.numel() for p in params))
    totals = np.zeros((2, 2, 4), dtype=np.int64)
    chunks = batches(sequences, args.length, args.batch, np.random.default_rng(args.seed), bucket=args.bucket)
    for n, blocks in enumerate(chunks, 1):
        previous = grad.sum((0, 1)) if observe else None
        denominator = counts(blocks, args.length)
        label_count = None
        if beliefs:
            label_count = sum(np.count_nonzero(row[-int(row[0]):] >= 0)
                              for seq, start in blocks for row in seq.rows[start:start+args.length])
        split = defaultdict(list)
        for block in blocks:
            split[groups[id(block[0])]].append(block)
        for key, group in split.items():
            totals[key] += counts(group, args.length)
            for start in range(0, len(group), micro_blocks):
                terms = losses(net, group[start:start+micro_blocks], args.length, denominator,
                               args.entropy, args.kl_penalty, weight, label_count)
                for j, loss in enumerate(terms):
                    partial = torch.autograd.grad(loss, params, allow_unused=True, retain_graph=j+1 < len(terms))
                    offset = 0
                    for p, g in zip(params, partial, strict=True):
                        if g is not None:
                            grad[key][j, offset:offset+p.numel()].add_(g.flatten())
                        offset += p.numel()
        if observe:
            observe(grad.sum((0, 1)) - previous)
    if not torch.isfinite(grad).all():
        raise ValueError('Nonfinite gradient')
    # Each logical PPO batch has equal weight, including the final partial one.
    return grad.div_(n), totals, n


def alignment(g):
    """Same-half pairs share opposing outcomes. Opposite halves share no deals."""
    a, b, c, d = g.reshape(4, -1)

    def cosine(x, y):
        scale = float(x.norm()) * float(y.norm())
        return float(x @ y)/scale if scale else None

    corp, runner = a+b, c+d
    return dict(norm=[float(corp.norm()), float(runner.norm())],
                within=[cosine(a, b), cosine(c, d)],
                cross_disjoint=[cosine(a, d), cosine(b, c)],
                cross_paired=[cosine(a, c), cosine(b, d)],
                cross_all=cosine(corp, runner))


def effect_alignment(g):
    """Contrast the auxiliary direction with actors from different games.

    The full direction sums over both seats as in the actual optimizer.
    The split pairs exclude each actor's games from the auxiliary gradient.
    """
    actors = g[:, :, :2].sum(2)
    auxiliary = g[:, :, 3].sum(0)

    def cosine(x, y):
        scale = float(x.norm()) * float(y.norm())
        return float(x @ y) / scale if scale else None

    return dict(actor=[cosine(actor.sum(0), auxiliary.sum(0)) for actor in actors],
                disjoint=[[cosine(actor[i], auxiliary[1-i]) for i in (0, 1)] for actor in actors])


def frozen_sample(folder, games, split_seed, runtime):
    from types import SimpleNamespace
    args = SimpleNamespace(**json.loads((folder / 'args.json').read_bytes()))
    spec = json.loads((folder / '0000.json').read_bytes())
    path = folder.with_suffix('.pt')
    workload = folder.parent / 'workload.json'
    history = args.profile == HISTORY_PROFILE + '-pass'
    if (args.profile != TEXT_PROFILE + '-pass' and not history or args.transfer or args.belief_mode != 'none'
            or args.pump_gae or not args.stream_audit or Path(args.checkpoint).resolve() != path.resolve()
            or digest(path) != args.checkpoint_sha256 or digest(workload) != args.workload_sha256):
        raise ValueError('Require the original audited compact-5/6-pass initial checkpoint and workload')
    first = schedules(json.loads(workload.read_bytes()), args.iterations, args.parallel)[0]
    if history:
        first['run_history'] = True
    if (spec != dict(first, forced_passes=True, live_ice=True, subroutines=True, captions=True, mode='policy', warmup=0)
            or games < 2 or games % 2 or games > spec['games']):
        raise ValueError('Use an even number of complete deals from round zero')
    net, ck = load(path, manual_schema(runtime, True, True, True, True, history), 'cpu')
    if (net.effects is None or folder.name not in ('scratch', 'imitation')
            or ck['metadata'].get('teacher_free') is not (folder.name == 'scratch')):
        raise ValueError('Missing dynamics head or incorrect checkpoint ancestry')
    ids = np.random.default_rng(split_seed).permutation(spec['games'])[:games].tolist()
    sample = replay(folder, spec, ids, runtime)
    net.eval()
    for pair in sample.values():
        for seq in pair:
            reconstruct(net, seq, args.length)
    return net, sample, args, ids


def measure(folder, games, split_seed, runtime, micro_blocks):
    net, sample, args, ids = frozen_sample(folder, games, split_seed, runtime)
    halves = {i: pos % 2 for pos, i in enumerate(ids)}
    g, counts_, n = gradients(net.train(), sample, halves, args, micro_blocks)
    stats = dict(main=alignment(g[:, :, 0]), other=alignment(g[:, :, 1]),
                 actor=alignment(g[:, :, :2].sum(2)), value=alignment(g[:, :, 2]),
                 dynamics=alignment(g[:, :, 3]), shared=alignment(g.sum(2)))
    return dict(lane=folder.name, profile=args.profile, effect_alignment=effect_alignment(g),
                mechanics_weight=getattr(args, 'mechanics_weight', DEFAULT_MECHANICS_WEIGHT), source=args.checkpoint_sha256, schedule=digest(folder/'0000.json'),
                choices=digest(folder/'0000.choices.json'), audit=digest(folder/'0000.audit.json'),
                halves=[ids[::2], ids[1::2]], split_seed=split_seed, seats=SEATS,
                reconstruction='frozen CPU FP32, logical batch mean pre-clip', batch=args.batch,
                length=args.length, batches=n, entropy=args.entropy, kl_penalty=args.kl_penalty,
                trunk_parameters=g.shape[-1], count_order=['voluntary', 'real', 'following', 'main'],
                counts=counts_.tolist(), alignment=stats)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('lanes', nargs='+', type=Path)
    p.add_argument('--games', type=positive, default=8, help='Even number of games per lane')
    p.add_argument('--split-seed', type=int, default=17)
    p.add_argument('--micro-blocks', type=positive, default=4, help='Memory limit only, not the PPO denominator')
    p.add_argument('--runtime', default='node')
    cli = p.parse_args()
    require_script(SCRIPT)
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    for lane in cli.lanes:
        print(json.dumps(measure(lane, cli.games, cli.split_seed, cli.runtime, cli.micro_blocks),
                         allow_nan=False), flush=True)
