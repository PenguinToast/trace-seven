"""E1372. Rank pre-click menus once and simulate only the chosen alternatives.

Use after verification and credit, before any learner updates. The existing
two-round live target applies to every eligible opening, even if no extra
simulation is allocated. The fixed full-pair comparison does not import this.
"""
from dataclasses import replace
from random import Random

import numpy as np
import torch

from checkpoint_window import require
import fork_arena
import fork_resume
import fork_update
from model import batch_rows


def distances(logits, readout, sizes):
    """Evaluate E1371 in FP32. Reject missing/extra moves, including interior gaps."""
    require(logits.ndim == 2 and readout.ndim == 3 and readout.shape[:2] == logits.shape
            and sizes.shape == (len(logits),), 'Invalid priority batch')
    mask = torch.arange(logits.size(1), device=logits.device)[None, :] < sizes[:, None]
    valid = ((sizes > 1) & (sizes <= logits.size(1)) &
             torch.where(mask, logits.isfinite(), logits.isneginf()).all(1))
    z = readout.float().masked_fill(~mask[:, :, None], 0.)
    p = logits.float().softmax(1)
    best = logits.argmax(1)
    i = torch.arange(len(best), device=best.device)
    d2 = (z - z[i, best][:, None]).square().sum(2)
    score = p[i, best] * (p*d2).sum(1)
    return score.masked_fill(~valid, torch.nan)


@torch.inference_mode()
def replay(net, openings, *, bf16=False):
    """One extra forward for the eligible menus. No log probabilities are replaced."""
    require(not net.training, 'Expected frozen rollout policy')
    if not openings:
        return np.empty(0, np.float32)
    rows, memories = [], []
    for seq, k in openings:
        row = seq.rows[k]
        require(row[4] == 1 and row[1] > 1, 'Expected a Runner decision')
        rows.append(row)
        memories.append(seq.behavior[k][2])
    # batch_rows starts at state feature 4 and stops after the legal actions.
    # Recorded move, result and any supervised label tail stay on the host.
    args = batch_rows(rows, net.device, net.spec)
    hidden = torch.as_tensor(np.stack(memories), device=net.device)
    sizes = torch.as_tensor([int(row[1]) for row in rows], device=net.device)
    before = []
    with net.policy[-1].register_forward_pre_hook(lambda module, args: before.append(args[0])):
        with torch.autocast(net.device.type, dtype=torch.bfloat16, enabled=bf16):
            logits, _, _, _ = net(*args, hidden=hidden, compute_belief=False)
    require(len(before) == 1, 'Unexpected action head')
    score = distances(logits, before[0], sizes).cpu().numpy()
    require(np.isfinite(score).all(), 'Invalid priority or legal mask')
    return score


def allocate(net, live, sequences, *, bf16=False, random_seed=None):
    """Return original deal IDs. A dedicated seed selects the matched random arm."""
    singles = fork_arena.single(live, sequences)
    ids = [i for i, root in enumerate(live['data']) if root]
    require(len(ids) == len(singles), 'Missing opening')
    n = len(ids)//2
    if random_seed is None:
        score = replay(net, [(s, k) for s, k, _, _ in singles], bf16=bf16)
        order = np.argsort(-score, kind='stable')
        return sorted(ids[j] for j in order[:n])
    require(type(random_seed) is int, 'Expected independent allocation seed')
    return sorted(Random(random_seed).sample(ids, n))


def subset(live, chosen):
    """Preserve deal numbering, replacement membership, clocks and both seats."""
    ids = {i for i, root in enumerate(live['data']) if root}
    keep = set(chosen)
    require(all(type(i) is int for i in chosen) and chosen == sorted(keep)
            and keep <= ids, 'Invalid selection')
    return dict(live, data=[root if i in keep else {} for i, root in enumerate(live['data'])])


def stage(live, sequences, chosen, forecasts, device='cpu'):
    """Use the existing paired PPO graph for mixed two-round supervision."""
    singles = fork_arena.single(live, sequences)
    selected = fork_arena.align(subset(live, chosen), sequences, forecasts)
    require(set(forecasts) == set(chosen), 'Missing or extraneous forecasts')
    single = fork_update.stage(sequences, singles, single_only=True)
    paired = fork_update.stage(sequences, selected)
    table = paired.rows.numpy()
    original = single.rows.numpy()
    for seq, k, pair, _ in singles:
        pos = single.offsets[id(seq)]+k
        if table[pos, 0] == 0:
            # Effective coefficient 1 gives the live action the entire term.
            # Both gathers are legal. The unused term has zero advantage.
            # The original sampling masses and logs remain untouched.
            table[pos] = 1., pair.live, pair.live, pair.old[0], pair.old[0], original[pos, 5], 0.
    return replace(paired, rows=paired.rows.to(device))


def collect(net, exe, work, live, sequences, *, bf16=False, graphs=None, workers=1, random_seed=None):
    """Run on the verified rollout. Supply the result to make_update(data, 'paired')."""
    chosen = allocate(net, live, sequences, bf16=bf16, random_seed=random_seed)
    values, cuts, stats = fork_resume.supplement(
        net, exe, work, subset(live, chosen), bf16=bf16, graphs=graphs, workers=workers)
    return stage(live, sequences, chosen, values, net.device), cuts, stats
