"""Memory-mapped games. The two players have independent return and memory streams."""
import json
import math
from collections import Counter
from copy import copy, deepcopy
from dataclasses import dataclass

import numpy as np
import torch
from torch.nn import functional as F

import hazard as flatline
import milestones
from model import state_width, BOARD, CHANGES, COMPACT_PROFILES, STATE, batch_rows


DEFAULT_MECHANICS_WEIGHT = .2


def check_mechanics_weight(weight, net):
    if type(weight) not in (int, float) or not math.isfinite(weight) or weight < 0:
        raise ValueError('Mechanics weight must be finite and nonnegative')
    if weight != DEFAULT_MECHANICS_WEIGHT and net.effects is None:
        raise ValueError('Changing the mechanics weight requires a mechanics head')


@dataclass
class Sequence:
    # One seat, one deal. For PPO, the corresponding on-policy log probability,
    # value baseline and input memory are retained for each step.
    rows: list
    result: int
    behavior: list | None = None
    returns: np.ndarray | None = None
    advantages: np.ndarray | None = None
    hazard: np.ndarray | None = None
    milestones: np.ndarray | None = None
    value_weights: np.ndarray | None = None


def designs(sequence, spec=None):
    # Both registered lists and identities appear before the first action.
    row = sequence.rows[0]
    at = 4 + (spec['dimensions']['state'] if spec else STATE)
    width = spec['dimensions']['board'] if spec else BOARD
    board = row[at:at + int(row[0]) * width].reshape(-1, width)
    return set(board[board[:, 1] <= 4, 0].tolist())


def preserve_coverage(train, validation, spec=None):
    # A rare design can occur in only one matchup in a short collection.
    # Move the entire deal back to training if it is its only source.
    seen = set()
    for seq in train[::2]:
        seen.update(designs(seq, spec))
    held_out = []
    for i in range(0, len(validation), 2):
        ids = designs(validation[i], spec)
        group = held_out if ids <= seen else train
        group.extend(validation[i:i+2])
        seen.update(ids)
    return train, held_out


def dataset(folder, spec):
    dims = spec['dimensions']
    manifest = json.loads((folder / 'collection.json').read_text(encoding='utf8'))
    train, validation = [], []
    total = 0
    for shard in range(manifest['workers']):
        file = folder / f'{shard:03}.bin'
        with file.open('rb') as f:
            header = json.loads(f.readline())
            if header['schema'] != spec or header['shard'] != shard or any(
                    header[k] != manifest[k] for k in ('pool', 'games', 'workers', 'seed', 'manual')):
                raise ValueError(f'Incompatible shard {file}')
            data = np.memmap(f, dtype='<i2', mode='r', offset=f.tell())
        pos = 0
        for game in range(shard, manifest['games'], manifest['workers']):
            # Keep both seats of each game together, including all its prompts.
            group = validation if (game + 1) % 20 == 0 else train
            outcomes = []
            for side in (0, 1):
                size = int(data[pos:pos+2].view('<i4')[0])
                if not 0 < size <= manifest['maxSteps']:
                    raise ValueError(f'Bad sequence length in {file}')
                pos += 2
                offsets = data[pos:pos + 2 * (size + 1)].view('<i4')
                pos += 2 * (size + 1)
                starts = pos + offsets[:-1].astype(np.int64)
                lengths = np.diff(offsets)
                board = data[starts].astype(np.int64)
                actions = data[starts+1].astype(np.int64)
                chosen = data[starts+2]
                expected = 4 + dims['state'] + board * (dims['board'] + 1) + actions * dims['actions']
                if (offsets[0] or np.any(lengths != expected)
                        or np.any(chosen < 0) or np.any(chosen >= actions) or np.any(data[starts+4] != side)):
                    raise ValueError(f'Invalid teacher actions or layout in {file}')
                outcome = int(data[starts[-1]+3])
                outcomes.append(outcome)
                view = np.asarray(data)
                group.append(Sequence([view[i:i+n] for i, n in zip(starts, lengths)], outcome))
                pos += int(offsets[-1])
                total += size
            if sorted(outcomes) != [-1, 1]:
                raise ValueError(f'Inconsistent returns in {file}')
        if pos != len(data):
            raise ValueError(f'Unexpected trailing data in {file}')
    if total != manifest['steps']:
        raise ValueError('Incomplete data')
    return preserve_coverage(train, validation, spec)


def pump_window(row, dims):
    """One Continue and otherwise only pumps, outside a live Runner encounter.

    Both encoders share the kind and pump columns in encode.ts. Use the
    projected run phase even if a choice obscures the current UI phase.
    """
    count = int(row[1])
    if count < 2 or row[4] != 1 or row[4 + 24] == 10:  # encounter-ice
        return False
    start = 4 + dims['state'] + int(row[0]) * dims['board']
    stride = dims['actions']
    found = False
    for at in range(start, start + count * stride, stride):
        if row[at + 1] == 12:  # Continue
            if found or row[at + 20]:
                return False
            found = True
        elif row[at + 20] != 1:
            return False
    return found


def _behavior_menus(seq, menus):
    """Verify the complete pre-action log probabilities before using the distribution."""
    n = len(seq.rows)
    counts = np.fromiter((r[1] for r in seq.rows), dtype=np.int64)
    if (not n or len(menus) != n or (counts < 1).any()
            or any(m.shape != (k,) for m, k in zip(menus, counts))):
        raise ValueError('Expected one aligned legal log probability vector per prompt')
    offsets = counts.cumsum() - counts
    moves = np.fromiter((r[2] for r in seq.rows), dtype=np.int64)
    flat = np.concatenate(menus, dtype=np.float64)
    if (not np.isfinite(flat).all() or (flat > 0).any() or (moves < 0).any() or (moves >= counts).any()
            or not np.array_equal(flat[offsets + moves], [b[0] for b in seq.behavior])):
        raise ValueError('Invalid or inconsistent behavior log probabilities')
    p = np.exp(flat)
    norm = np.add.reduceat(p, offsets)
    if not np.allclose(norm, 1., rtol=0., atol=1e-5):
        raise ValueError('Unnormalized behavior policy')
    return p, offsets, norm


def uncertainty_ticks(seq, menus):
    """Fractional decisions from the frozen behavior distribution, before sampling.

    Twice the probability of two independent policy draws disagreeing, capped
    at one. A balanced binary choice costs one decision, a forced move zero.
    Neither the realized choice nor the result determines this clock.
    """
    p, offsets, norm = _behavior_menus(seq, menus)
    return np.clip(2 * (1 - np.add.reduceat(p*p, offsets) / norm**2), 0., 1.)


def decision_critic(sequences, menus):
    """Freeze critic weights for both passes, normalizing once per seat across deals."""
    groups = ([], [])
    for seq, logp in zip(sequences, menus, strict=True):
        p, offsets, norm = _behavior_menus(seq, logp)
        side = seq.rows[0][4]
        if side not in (0, 1) or any(row[4] != side for row in seq.rows) or seq.value_weights is not None:
            raise ValueError('Expected unweighted histories from one seat')
        quiet = np.maximum.reduceat(p, offsets) / norm > .99
        groups[side].append((seq, quiet))
    if not groups[0] or len(groups[0]) != len(groups[1]):
        raise ValueError('Expected both seats of every game')
    report = {}
    for name, group in zip(('corp', 'runner'), groups, strict=True):
        mask = np.concatenate([m for _, m in group])
        scale = len(mask) / (len(mask) - .75 * int(mask.sum()))
        for seq, quiet in group:
            seq.value_weights = (np.where(quiet, .25, 1.) * scale).astype(np.float32)
        # Only these diagnostics use outcomes. The mask and weights above
        # depend solely on the frozen policy and each real menu.
        errors = np.concatenate([np.array([v[1] for v in seq.behavior]) - seq.result for seq, _ in group])
        def brier(subset):
            return float(np.mean(errors[subset]**2)/4) if subset.any() else None
        report[name] = dict(rows=len(mask), quiet=int(mask.sum()), scale=scale,
                            quiet_brier=brier(mask), other_brier=brier(~mask))
    return report


def credit(seq, actor_lambda, value_lambda, *, pump_spec=None, log_menus=None):
    """Undiscounted GAE on one seat's decision clock, before shuffling blocks.

    For zero intermediate rewards the lambda return is the convex combination
    of the next decision's old value and its lambda return. Forced transitions
    consume no decisions. They still receive a value target. With pump_spec,
    return a diagnostic mask of windows using actor lambda one. The window's
    own PPO term is unchanged by its lambda, which only affects earlier steps.
    With log_menus, return fractional ticks for the actor clock instead.
    """
    if seq.result not in (-1, 1) or len(seq.rows) != len(seq.behavior):
        raise ValueError('Expected one complete seat trajectory')
    if pump_spec is not None and pump_spec['version'] not in (1, 2):
        raise ValueError('Check pump and encounter codes for the new encoder')
    if log_menus is not None and pump_spec is not None:
        raise ValueError('Choose a single actor credit experiment')
    ticks = uncertainty_ticks(seq, log_menus) if log_menus is not None else None
    windows = np.zeros(len(seq.rows), dtype=bool) if pump_spec is not None else None
    seq.returns = np.empty(len(seq.rows), dtype=np.float32)
    seq.advantages = np.empty_like(seq.returns)
    actor = critic = seq.result
    for i in reversed(range(len(seq.rows))):
        old = seq.behavior[i][1]
        seq.returns[i] = critic
        seq.advantages[i] = actor - old
        if seq.rows[i][1] > 1:
            decay = actor_lambda if ticks is None else actor_lambda ** float(ticks[i])
            if windows is not None and pump_window(seq.rows[i], pump_spec['dimensions']):
                windows[i] = True
                decay = 1.
            actor = old + decay * (actor - old)
            critic = old + value_lambda * (critic - old)
    return ticks if ticks is not None else windows


def uncertainty_summary(records):
    """Report both actor RMS values over the same voluntary decisions."""
    out = {}
    for seat, name in enumerate(('corp', 'runner')):
        parts = []
        for seq, ticks, reference in records:
            if seq.rows[0][4] == seat:
                active = np.fromiter((row[1] > 1 for row in seq.rows), dtype=bool)
                parts.append(np.stack((ticks, reference, seq.advantages))[:, active])
        t, old, new = np.concatenate(parts, axis=1)
        out[name] = dict(decisions=len(t), mean_tick=float(t.mean()) if t.size else None,
                         sign_changes=int(np.count_nonzero(np.sign(old) != np.sign(new))),
                         standard_rms=float(np.mean(old**2)**.5) if t.size else None,
                         actor_rms=float(np.mean(new**2)**.5) if t.size else None)
    return out


def pump_advantage(masked):
    """Summarize final actor inputs once per voluntary Runner choice."""
    counts, squares = [0, 0], [0., 0.]
    for seq, windows in masked:
        for row, advantage, eligible in zip(seq.rows, seq.advantages, windows, strict=True):
            if row[4] == 1 and row[1] > 1:
                group = int(eligible)
                counts[group] += 1
                squares[group] += float(advantage) ** 2
    return {key: dict(count=n, rms=round((squares[i] / n) ** .5, 6) if n else None)
            for i, (key, n) in enumerate(zip(('other', 'eligible'), counts))}


def main_credit(seq, spec, weight):
    """Blend into the actor advantages after credit(), before chunking a seat.

    Each voluntary main action looks ahead to this seat's next such choice,
    across any intervening turns or windows. Use its frozen pre-action value,
    or the actual outcome when no such decision remains. The blend does not
    propagate recursively or change the critic, observations or legal moves.

    Both encode.ts and rust/src/tensor.rs pack four header words, including
    menu size at row[1]. State[0,1,3] at row[4,5,7] are the deciding seat,
    active seat (Corp 0, Runner 1), and one-based phase (action 2). State[4]
    and state[24] describe a window and run respectively, not the decision.
    """
    if not 0 <= weight <= 1:
        raise ValueError('Main credit weight must be in [0,1]')
    if (spec.get('version') != 2 or spec.get('dimensions') != dict(state=48, board=32, actions=36)
            or ('profile' in spec and spec['profile'] not in COMPACT_PROFILES)):
        raise ValueError('Main credit requires full v2 or a supported compact v2 observation')
    n = len(seq.rows)
    if (not n or seq.result not in (-1, 1) or seq.behavior is None or len(seq.behavior) != n
            or seq.returns is None or seq.advantages is None
            or len(seq.returns) != n or len(seq.advantages) != n):
        raise ValueError('Apply credit() to one complete seat trajectory first')
    mask = np.zeros(n, dtype=bool)
    seat = None
    for i, row in enumerate(seq.rows):
        if len(row) < 4 + STATE or row[1] < 1 or row[4] not in (0, 1) or row[5] not in (0, 1):
            raise ValueError('Invalid menu or seat in main credit trajectory')
        if seat is None:
            seat = row[4]
        elif row[4] != seat:
            raise ValueError('Main credit cannot mix deciding seats')
        mask[i] = row[1] > 1 and row[5] == seat and row[7] == 2

    if weight:
        following = float(seq.result)
        for i in np.flatnonzero(mask)[::-1]:
            old = float(seq.behavior[i][1])
            seq.advantages[i] = (1 - weight) * float(seq.advantages[i]) + weight * (following - old)
            following = old
    return mask


def main_advantage(masked):
    """Choice-weighted final actor RMS and game-weighted win calibration.

    Average each seat's old win forecasts and Brier errors within a game
    first, so a match with many ordering prompts gets one calibration vote
    per represented group. Forced decisions enter neither group.
    """
    totals = {side: {key: Counter() for key in ('main', 'other')} for side in ('corp', 'runner')}
    for seq, main in masked:
        seat = totals[('corp', 'runner')[int(seq.rows[0][4])]]
        active = np.fromiter((r[1] > 1 for r in seq.rows), dtype=bool)
        predictions = np.fromiter(((float(b[1]) + 1) / 2 for b in seq.behavior), dtype=float)
        win = (seq.result + 1) / 2
        for key, group in (('main', main), ('other', active & ~main)):
            if not group.any():
                continue
            a = seq.advantages[group].astype(float)
            p = predictions[group]
            record = seat[key]
            record['count'] += len(a)
            record['squares'] += float(a @ a)
            record['games'] += 1
            record['predicted'] += float(p.mean())
            record['observed'] += float(win)
            record['brier'] += float(((p - win) ** 2).mean())
    for seat in totals.values():
        for key, record in seat.items():
            count, games = record['count'], record['games']
            seat[key] = dict(count=count, games=games,
                             rms=round(math.sqrt(record['squares'] / count), 6) if count else None,
                             **{name: round(record[name] / games, 6) if games else None
                                for name in ('predicted', 'observed', 'brier')})
    return totals


# index_bench only. Training continues to pass a boolean for bucket.
PASS_SIX = 'pass-six'


def batches(sequences, length, batch_size, rng, bucket=False):
    # Shuffle blocks, never the order within a block. Zero-weight padding at
    # the tail keeps short games and the last (often decisive) move.
    blocks = [(s, i) for s in sequences for i in range(0, len(s.rows), length)]
    rng.shuffle(blocks)
    count = max(1, batch_size // length)
    if not bucket or count == 1:
        for start in range(0, len(blocks), count):
            yield blocks[start:start + count]
        return

    band = 6 if bucket == PASS_SIX else 8

    def shape(block):
        seq, start = block
        part = seq.rows[start:start + length]
        actions = max(int(row[1]) for row in part)
        return (actions + band - 1) // band, max(int(row[0]) for row in part)

    # Keep the original random partial batch, including in the pass-wide arm.
    # The incumbent's shallow copy shares NumPy's bit generator, whereas
    # random.Random copies are independent. Reproduce both behaviours.
    order = copy(rng)
    full = len(blocks) // count * count
    span = 16 * count
    if bucket == PASS_SIX and full:
        independent = deepcopy(rng)
        for start in range(0, full, span):
            order.shuffle(list(range(min(span, full - start) // count)))
        order, span = independent, full
    for start in range(0, full, span):
        window = sorted(blocks[start:min(full, start + span)], key=shape)
        groups = [window[i:i+count] for i in range(0, len(window), count)]
        order.shuffle(groups)
        yield from groups
    if full < len(blocks):
        yield blocks[full:]


def _host_batch(net, blocks, length, rl, beliefs):
    device = net.device
    n = len(blocks) * length
    rows, memories, following = [], [], []
    # value target, real step, behavior log probability, frozen advantage
    weighted = rl and getattr(blocks[0][0], 'value_weights', None) is not None
    targets = np.zeros((n, 5 if weighted else 4), dtype=np.float32)
    for j, (seq, start) in enumerate(blocks):
        part = seq.rows[start:start + length]
        rows.extend(part)
        rows.extend([part[-1]] * (length - len(part)))
        if net.effects is not None:
            after = seq.rows[start+1:start+length+1]
            following.extend(row[4:4+STATE] for row in after)
            following.extend([None] * (length - len(after)))
        dst = targets[j*length:j*length + len(part)]
        dst[:, 0], dst[:, 1] = seq.result, 1.
        if rl:
            behavior = seq.behavior[start:start+length]
            memories.append(behavior[0][2])
            dst[:, 0] = seq.returns[start:start+length]
            dst[:, 2] = [item[0] for item in behavior]
            dst[:, 3] = seq.advantages[start:start+length]
            if weighted != (getattr(seq, 'value_weights', None) is not None):
                raise ValueError('Mixed critic weights in batch')
            if weighted:
                dst[:, 4] = seq.value_weights[start:start+length]
    hidden = (torch.as_tensor(np.stack(memories), device=device) if rl
              else torch.zeros(len(blocks), state_width(net), device=device))
    state, board, actions = batch_rows(rows, device, net.spec)
    target = torch.from_numpy(targets).to(device)
    answer = torch.as_tensor(np.array([row[2] for row in rows], dtype=np.int64), device=device)
    after = valid_effects = labels = None
    if following:
        valid_effects = torch.as_tensor([x is not None for x in following], device=device)
        blank = np.zeros(STATE, dtype=np.int16)
        after = torch.as_tensor(np.stack([blank if x is None else x for x in following]), device=device)
    if beliefs:
        raw = np.full(board.shape[:2], -1, dtype=np.float32)
        for dst, row, real in zip(raw, rows, targets[:, 1]):
            if real:
                b = int(row[0])
                dst[:b] = row[-b:]
        if (raw >= 0).any():
            labels = torch.from_numpy(raw).to(device)
    return (state, board, actions), hidden, target, answer, after, valid_effects, labels


def runner_exploration(state, actions, logp, active, num_kinds):
    """Cross entropy from equal mass per legal action kind on Runner main menus.

    Each legal move of a kind shares its mass. The derivative w.r.t. logits
    remains nonzero for a neglected move even when its probability underflows.
    The policy that generated the batch and PPO ratios stay unchanged.
    """
    main = (state[:, 0] == 1) & (state[:, 1] == 1) & (state[:, 3] == 2) & (state[:, 24] == 0)
    mask = active * main
    kinds = actions[:, :, 1].long()
    legal = kinds != 0
    # The encoder uses positive kind indices, with zero reserved for padding.
    counts = kinds.new_zeros(len(kinds), num_kinds)
    counts.scatter_add_(1, kinds, torch.ones_like(kinds))
    same = counts.gather(1, kinds)
    weights = legal.float() / same
    weights /= weights.sum(1, keepdim=True).clamp_min(1.)
    cost = -(logp.masked_fill(~legal, 0.) * weights).sum(1)
    total = (cost * mask).sum()
    with torch.no_grad():
        probability = logp.exp() * mask[:, None]
        # The engine encodes both normal installed-card abilities (8)
        # and explicit Runner abilities (9). Play is kind 4.
        ability = (kinds == 8) | (kinds == 9)
        play = kinds == 4
        stats = torch.stack([mask.sum(), total.detach(), (mask * ability.any(1)).sum(),
                             (probability * ability).sum(), (mask * play.any(1)).sum(),
                             (probability * play).sum()])
    return total, stats


def clone_weights(advantage, active, length, mode):
    """Detached on-policy imitation mass. Each recurrent block belongs to one seat of one game."""
    positive = advantage.detach().clamp_min(0.) * active
    if mode == 'positive':
        return positive
    if mode != 'uniform':
        raise ValueError('Unknown self-cloning objective')
    valid = active.reshape(-1, length)
    mass = positive.reshape(-1, length).sum(1, keepdim=True)
    return (valid * (mass / valid.sum(1, keepdim=True).clamp_min(1))).flatten()


def hedge_ratio(logits, logp, answer, ratio):
    """Keep PPO's ratio and clip decisions but change the actor's logit gradient.

    For current menu probabilities p and m legal actions, q=min(4p,1/m).
    Replace the gradient of log p(a) by (q_a/p_a) times the chosen logit
    minus the q-weighted mean logit, with all weights stopped. Unclipped,
    summing over sampled actions cancels a constant advantage baseline.
    """
    with torch.no_grad():
        legal = logp.isfinite()
        size = legal.sum(1, keepdim=True).clamp_min(1)
        p = logp.exp()
        weight = (size * p).clamp_min(.25).reciprocal()
        q = weight * p
        q = q / q.sum(1, keepdim=True).clamp_min(1e-12)
        chosen_weight = weight.gather(1, answer[:, None]).squeeze(1)
    safe = logits.masked_fill(~legal, 0.)
    centered = safe.gather(1, answer[:, None]).squeeze(1) - (q * safe).sum(1)
    # Subtract before adding, so the scalar ratio is bit-for-bit unchanged.
    return ratio.detach() * (1. + chosen_weight * (centered - centered.detach()))


def update(net, optimizer, blocks, length, rl, amp, bonus=.005, kl_penalty=0., beliefs=None,
           slots=None, detached=False, hazard=None, resident=None, runner_barrier=0., exploration=None,
           *, backward_only=False, change_indices=CHANGES, mechanics_weight=DEFAULT_MECHANICS_WEIGHT,
           critic_share=1., memory_credit=None, draw=None, critic_loss=None, self_clone=None, bounded_hedge=False,
           reference_kl=False, policy_logits=None):
    if reference_kl and (not rl or not backward_only or draw is not None or self_clone or bounded_hedge
                         or length != 16 or resident is None):
        raise ValueError('Reference KL requires ordinary queued PPO on 16-step histories')
    if bounded_hedge and (not rl or not backward_only or draw is not None or self_clone or length != 16):
        raise ValueError('Bounded Hedge requires ordinary queued PPO on 16-step histories')
    if self_clone is not None and (not rl or not backward_only or draw is not None or length != 16):
        raise ValueError('Self-cloning requires queued PPO on 16-step histories')
    if critic_loss is not None and (critic_loss != 'soft' or not rl or optimizer is None or draw is not None):
        raise ValueError('Soft critic loss requires ordinary PPO training')
    if draw is not None and (not rl or runner_barrier or beliefs is not False or hazard is not None
                             or detached or backward_only or critic_share != 1. or memory_credit):
        raise ValueError('Sampled blocks require ordinary PPO without optional objectives')
    if memory_credit is not None and (memory_credit not in ('detached', 'connected') or optimizer is None
                                      or type(length) is not int or length != 32):
        raise ValueError('Memory credit requires detached or connected training on 32 steps per history')
    check_mechanics_weight(mechanics_weight, net)
    if type(critic_share) not in (float, int) or not 0 <= critic_share <= 1 or (not rl and critic_share != 1.):
        raise ValueError('Expected PPO critic share between zero and one')
    if beliefs is None:
        beliefs = not rl
    if backward_only and (not rl or optimizer is None or beliefs or detached or hazard is not None):
        raise ValueError('Backward-only capture requires PPO without auxiliary optimizers or beliefs')
    device = net.device
    n = len(blocks) * length
    if resident is not None and not rl:
        raise ValueError('Resident trajectories are for PPO only')
    batch = (resident.gather(blocks, length, beliefs or detached) if resident is not None
             else _host_batch(net, blocks, length, rl, beliefs or detached))
    (state, board, actions), hidden, targets, answer, after, valid_effects, labels = batch
    layout = resident.readout_layout(blocks, actions.size(1)) if resident is not None else None
    following = net.effects is not None
    prefix = getattr(resident, 'shared_registration', 0)
    board_layout = (resident.board_layout(blocks, board.size(1))
                    if getattr(resident, 'share_board', False) else None)
    link_bounds = (resident.link_bounds(blocks, board.size(1))
                   if getattr(resident, 'bound_links', False) else None)
    if slots is not None:
        slots['steps'] += n
        slots['board'] += n * board.size(1)
        slots['actions'] += n * actions.size(1)
    weighted = targets.size(1) == 5
    if weighted and critic_loss is not None:
        raise ValueError('Cannot mix soft critic loss and critic weighting')
    if draw is not None and weighted:
        raise ValueError('Cannot mix sampled PPO and critic weighting')
    y, valid, old_logp, advantage = (targets[:, :4] if weighted else targets).unbind(1)
    active = valid * (actions[:, :, 1].count_nonzero(dim=1) > 1)
    choices = active.sum().clamp_min(1)
    effect_loss = torch.zeros((), device=device)
    outcomes = None
    if hazard is not None:
        source = milestones if isinstance(hazard, milestones.Milestones) else flatline
        outcomes = source.batch_labels(blocks, length)
    with torch.set_grad_enabled(optimizer is not None):
        with torch.autocast(device.type, dtype=torch.bfloat16, enabled=amp):
            output = net(state, board, actions, hidden=hidden, selected=answer if following else None,
                         detach_belief=detached, return_chosen=outcomes is not None,
                         compute_belief=labels is not None, readout_layout=layout,
                         **(dict(board_layout=board_layout) if board_layout is not None else {}),
                         **(dict(link_bounds=link_bounds) if link_bounds is not None else {}),
                         **(dict(memory_credit=memory_credit) if memory_credit is not None else {}),
                         **(dict(registered=prefix) if prefix else {}),
                         **(dict(return_value_logit=True) if critic_loss is not None else {}),
                         **(dict(critic_share=critic_share) if critic_share != 1. else {}))
            logits, value, belief, _ = output[:4]
        if following:
            delta = (after - state)[:, change_indices].float().asinh()
            error = F.smooth_l1_loss(output[4], delta, reduction='none').mean(1)
            effect_errors = error * valid_effects
            effect_loss = effect_errors.sum() / valid_effects.sum().clamp_min(1)
        if policy_logits is not None:
            if not rl or device.type != 'cpu' or resident is not None or backward_only:
                raise ValueError('Expected CPU rollout replay')
            logits = policy_logits(logits, blocks, length)
        logp = logits.log_softmax(1)
        selected = logp.gather(1, answer[:, None]).squeeze(1)
        error = (value - y).square() * valid
        critic = error.sum() / valid.sum()
        entropy = -(logp.exp() * logp.masked_fill(~logp.isfinite(), 0.)).sum(1)
        drift = clipped = torch.zeros((), device=device)
        if rl:
            log_ratio = selected - old_logp
            ratio = log_ratio.exp()
            divergences = (ratio - 1. - log_ratio) * active
            drift = divergences.sum()
            clipped = (((ratio - 1.).abs() > .2) * active).sum()
            if bounded_hedge:
                ratio = hedge_ratio(logits, logp, answer, ratio)
            surrogate = torch.minimum(ratio * advantage, ratio.clamp(.8, 1.2) * advantage)
            policy = -((surrogate + bonus * entropy) * active).sum() / choices
            # Leave value_mse unweighted and on the original signed scale.
            objective = (error * targets[:, 4]).sum() / valid.sum() if weighted else critic
            if critic_loss == 'soft':
                # tanh(z) = 2*sigmoid(2z)-1. Preserve the .95 lambda target,
                # replacing only the squared loss. Freeze the pre-tanh RMS
                # match (.81 on the first E273 training rotation) across seats.
                bce = F.binary_cross_entropy_with_logits(2 * output[-1], (1 + y) * .5, reduction='none')
                objective = 2 * .81 * (bce * valid).sum() / valid.sum()
            loss = policy + .25 * objective + kl_penalty * drift / choices
            if reference_kl:
                from reference_kl import COEFFICIENT, divergence, gather
                reference_cost = divergence(logp, gather(resident, logp.size(1)), active)
                loss = loss + COEFFICIENT * reference_cost / choices
            if self_clone is not None:
                # Extra supervised log likelihood on this audited rollout only.
                # Leave the PPO ratio, clipping, reported policy and critic targets untouched.
                weight = clone_weights(advantage, active, length, self_clone)
                loss = loss - .5 * (weight * selected).sum() / choices
            if runner_barrier:
                barrier, stats = runner_exploration(state, actions, logp, active, net.kind.num_embeddings)
                loss = loss + runner_barrier * barrier / choices
                if exploration is not None:
                    exploration.add_(stats)
        else:
            policy = -(selected * active).sum() / choices
            loss = policy + .1 * critic
        accuracy = torch.zeros(4, device=device)
        probe_loss = None
        # No head gradients on an unlabeled batch. Even a zero gradient
        # tensor would advance AdamW's moments and trigger weight decay.
        if labels is not None:
            mask = labels >= 0
            auxiliary = F.binary_cross_entropy_with_logits(belief, labels.clamp_min(0), reduction='none')
            auxiliary = .2 * ((auxiliary * mask).sum() / mask.sum())
            if detached:
                probe_loss = auxiliary
            else:
                loss = loss + auxiliary
            with torch.no_grad():
                err = (belief.sigmoid() - labels).square()
                roots = mask & (board[:, :, 1] == 16)
                accuracy = torch.stack([(err * mask).sum(), mask.sum(), (err * roots).sum(), roots.sum()])
        # Keep reporting the unweighted prediction error even when disabled.
        # Omit the term at zero so AdamW leaves the unused head untouched.
        if draw is not None:
            # The optimizer estimates the original *full* minibatch objective.
            # Keep diagnostics on the actual sampled rows and report their
            # coverage separately. Self-normalizing here would introduce bias.
            if (np.shape(draw.weights) != (len(blocks),) or draw.steps < 1
                    or not 0 <= draw.choices <= draw.steps or not 0 <= draw.following <= draw.steps
                    or not np.isfinite(draw.weights).all() or (draw.weights < 1).any()):
                raise ValueError('Invalid block selection')
            w = torch.from_numpy(draw.weights).to(device, non_blocking=True).repeat_interleave(length)
            policy_rows = -(surrogate + bonus * entropy) * active + kl_penalty * divergences
            loss = (w * policy_rows).sum() / max(1, draw.choices)
            loss = loss + .25 * (w * error).sum() / draw.steps
            if following and mechanics_weight:
                loss = loss + mechanics_weight * (w * effect_errors).sum() / max(1, draw.following)
        elif mechanics_weight:
            loss = loss + mechanics_weight * effect_loss
        if outcomes is not None:
            outcome_loss = hazard.loss(output[5], outcomes)
            if hazard.mode == 'shared':
                loss = loss + outcome_loss
        if optimizer is not None:
            optimizer.zero_grad(set_to_none=True)
            if outcomes is not None:
                hazard.optimizer.zero_grad(set_to_none=True)
            loss.backward()
            if not backward_only:
                torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=True)
                if probe_loss is not None:
                    # Until now the probe has no gradients. Its detached graph
                    # and separate clip cannot rescale the policy's AdamW update.
                    probe_loss.backward()
                    torch.nn.utils.clip_grad_norm_(net.belief.parameters(), 1., error_if_nonfinite=True)
                if outcomes is not None:
                    if hazard.mode == 'detached':
                        outcome_loss.backward()
                    # Keep the separate head out of the policy gradient norm.
                    torch.nn.utils.clip_grad_norm_(hazard.head.parameters(), 1., error_if_nonfinite=True)
                    hazard.optimizer.step()
                optimizer.step()
        hits = (selected >= logp.amax(1) - 1e-6).float() * active
        totals = torch.stack([active.sum(), hits.sum(), policy * active.sum(), valid.sum(),
                              critic * valid.sum(), (entropy * active).sum(), drift, clipped, effect_loss * valid.sum()])
        if reference_kl:
            return torch.cat([totals.detach(), accuracy, reference_cost.detach().view(1)])
        return torch.cat([totals.detach(), accuracy])


def epoch(net, optimizer, sequences, args, rng, rl=False, hazard=None, resident=None, *, sampler=None, encoder=None):
    mode = getattr(args, 'belief_mode', None)
    if mode is None:
        mode = 'shared' if not rl or getattr(args, 'beliefs', False) else 'none'
    if mode not in ('none', 'shared', 'detached'):
        raise ValueError('Expected belief mode none, shared or detached')
    if hazard is not None:
        if not rl:
            raise ValueError('Use outcome supervision only in neural self-play')
        hazard.totals.zero_()
    net.train(optimizer is not None)
    amp = net.device.type == 'cuda' and torch.cuda.is_bf16_supported() and (not rl or args.bf16)
    coefficient = getattr(args, 'runner_barrier', 0.) if rl else 0.
    mechanics_weight = getattr(args, 'mechanics_weight', DEFAULT_MECHANICS_WEIGHT) if rl else DEFAULT_MECHANICS_WEIGHT
    exploration = torch.zeros(6, device=net.device, dtype=torch.float64) if coefficient else None
    reference = getattr(args, 'reference_kl', False)
    if reference and encoder is None:
        raise ValueError('Reference KL requires the shared encoder')
    metrics = torch.zeros(14 if reference else 13, device=net.device, dtype=torch.float64)
    allocation = dict(steps=0, board=0, actions=0) if rl and getattr(args, 'profile', False) else None
    chunks = batches(sequences, args.length, args.batch, rng, bucket=getattr(args, 'bucket', False))
    queued = getattr(args, 'queued_ppo', False)
    if encoder is not None and (not queued or encoder.layout.cache is not resident or hasattr(args, 'critic_loss')):
        raise ValueError('Shared encodings require the same queued PPO rollout and ordinary critic')
    pairing = None
    if getattr(args, 'pair_gradients', False) and (encoder is None or sampler is not None):
        raise ValueError('Pairing requires ordinary shared-encoder PPO')
    if getattr(args, 'self_clone', None) is not None and encoder is None:
        raise ValueError('Self-cloning requires the shared encoder')
    if getattr(args, 'bounded_hedge', False) and encoder is None:
        raise ValueError('Bounded Hedge requires the shared encoder')
    batch_update = update if encoder is None else encoder.update
    indices = CHANGES
    if queued:
        from resident import Schedule
        if (not rl or optimizer is None or mode != 'none' or hazard is not None or coefficient
                or not getattr(args, 'bucket', False) or resident is None or not getattr(args, 'audit_workers', 0)):
            raise ValueError('Queued PPO requires audited bucketed resident updates')
        resident = Schedule(resident, chunks)
        chunks = resident.chunks
        if getattr(args, 'pair_gradients', False):
            from gradient_pairs import GradientPairs
            pairing = GradientPairs(net.parameters(), map(len, chunks))
        indices = torch.as_tensor(CHANGES, device=net.device)
        norms = []
    if sampler is not None and (resident is None or queued or not rl or mode != 'none'
                                or args.length != sampler.population.length):
        raise ValueError('Expected ordinary resident PPO blocks')
    for i, chunk in enumerate(chunks, 1):
        draw = None
        if sampler is not None:
            chunk, draw = sampler.select(chunk)
        metrics += batch_update(net, optimizer, chunk, args.length, rl, amp,
                          args.entropy if rl else 0., args.kl_penalty if rl else 0., beliefs=mode != 'none',
                          slots=allocation, detached=mode == 'detached', hazard=hazard, resident=resident,
                          runner_barrier=coefficient, exploration=exploration, mechanics_weight=mechanics_weight,
                          critic_share=getattr(args, 'critic_share', 1.) if rl else 1.,
                          backward_only=queued, change_indices=indices, memory_credit=getattr(args, 'memory_credit', None),
                          **(dict(policy_logits=args.policy_logits) if hasattr(args, 'policy_logits') else {}),
                          **(dict(critic_loss=args.critic_loss) if hasattr(args, 'critic_loss') else {}),
                          **(dict(draw=draw) if sampler is not None else {}))
        if queued:
            # Keep clipping and AdamW in order on the same stream. Only the
            # host check is delayed. On failure the worker must exit.
            if pairing is not None and not pairing.ready(i-1):
                continue
            norms.append(torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=False))
            optimizer.step()
            if len(norms) == 128 or i == len(chunks):
                if not torch.isfinite(torch.stack(norms)).all():
                    raise RuntimeError('Nonfinite queued PPO gradient norm')
                norms.clear()
        elif i % 250 == 0:
            print(f'  batch {i}, choices {int(metrics[0]):,}, loss {float(metrics[2]/metrics[0]):.4f}', flush=True)
    if queued and (norms or resident.next != len(chunks) or not torch.isfinite(metrics).all()):
        raise RuntimeError('Incomplete or nonfinite queued PPO epoch')
    values = metrics.tolist()
    cost = values.pop() if reference else None
    count, correct, policy, steps, critic, entropy, drift, clipped, effect_loss, brier, labels, roots, slots = values
    if not count:
        raise ValueError('No multi-option decisions')
    result = dict(steps=int(steps), choices=int(count), policy_loss=round(policy/count, 5),
                  value_mse=round(critic/steps, 5), entropy=round(entropy/count, 5))
    if encoder is not None:
        result['batches'] = resident.next
        if pairing is not None:
            result['pairing'] = pairing.receipt()
    if sampler is not None:
        result['block_sample'] = sampler.receipt(int(steps), int(count))
    if allocation is not None:
        # Count real entries on the CPU without synchronizing each GPU batch.
        chunks = (s.rows for s in sequences) if sampler is None else sampler.selected_rows(sequences)
        board = actions = 0
        for rows in chunks:
            for r in rows:
                board += int(r[0])
                actions += int(r[1])
        live = dict(steps=int(steps), board=board, actions=actions)
        result['padding'] = {k: dict(live=live[k], allocated=n, multiple=round(n / live[k], 3))
                             for k, n in allocation.items()}
    if exploration is not None:
        menus, cost, ability_n, ability, play_n, play = exploration.tolist()
        result['runner_exploration'] = dict(menus=int(menus), cross_entropy=round(cost/max(1, menus), 6),
                                            ability_menus=int(ability_n), ability_mass=round(ability/max(1, ability_n), 6),
                                            play_mass=round(play/max(1, play_n), 6))
    if getattr(args, 'bounded_hedge', False):
        result['bounded_hedge'] = True
    if reference:
        result['reference_kl'] = cost / count
    if net.effects is not None:
        result['change_loss'] = round(effect_loss/steps, 5)
        if mechanics_weight != DEFAULT_MECHANICS_WEIGHT:
            result['mechanics_weight'] = mechanics_weight
    if labels:
        result['belief_brier'] = round(brier/labels, 5)
    if slots:
        result['root_brier'] = round(roots/slots, 5)
    if hazard is not None:
        result['milestones' if isinstance(hazard, milestones.Milestones) else 'hazard'] = hazard.report()
    if rl:
        result.update(behavior_kl=round(drift/count, 6), clip_fraction=round(clipped/count, 5))
    else:
        result['teacher_top_score'] = round(correct/count, 5)
    return result
