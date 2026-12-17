"""Memory-mapped games. The two players have independent return and memory streams."""
import json
from dataclasses import dataclass

import numpy as np
import torch
from torch.nn import functional as F

from model import ACTION, BOARD, STATE, batch_rows


@dataclass
class Sequence:
    # One seat, one deal. For PPO, the corresponding on-policy log probability,
    # value baseline and input memory are retained for each step.
    rows: list
    result: int
    behavior: list | None = None


def designs(sequence):
    # Both registered lists and identities appear before the first action.
    row = sequence.rows[0]
    at = 4 + STATE
    board = row[at:at + int(row[0]) * BOARD].reshape(-1, BOARD)
    return set(board[board[:, 1] <= 4, 0].tolist())


def preserve_coverage(train, validation):
    # A rare design can occur in only one matchup in a short collection.
    # Move the entire deal back to training if it is its only source.
    seen = set()
    for seq in train[::2]:
        seen.update(designs(seq))
    held_out = []
    for i in range(0, len(validation), 2):
        ids = designs(validation[i])
        group = held_out if ids <= seen else train
        group.extend(validation[i:i+2])
        seen.update(ids)
    return train, held_out


def dataset(folder, spec):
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
                if (offsets[0] or np.any(lengths != 4 + STATE + board * (BOARD + 1) + actions * ACTION)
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
    return preserve_coverage(train, validation)


def batches(sequences, length, batch_size, rng):
    # Shuffle blocks, never the order within a block. Zero-weight padding at
    # the tail keeps short games and the last (often decisive) move.
    blocks = [(s, i) for s in sequences for i in range(0, len(s.rows), length)]
    rng.shuffle(blocks)
    count = max(1, batch_size // length)
    for start in range(0, len(blocks), count):
        yield blocks[start:start + count]


def update(net, optimizer, blocks, length, rl, amp):
    device = net.device
    n = len(blocks) * length
    rows, memories = [], []
    # result, real step, previous log probability, previous value
    targets = np.zeros((n, 4), dtype=np.float32)
    for j, (seq, start) in enumerate(blocks):
        part = seq.rows[start:start + length]
        rows.extend(part)
        rows.extend([part[-1]] * (length - len(part)))
        dst = targets[j*length:j*length + len(part)]
        dst[:, 0], dst[:, 1] = seq.result, 1.
        if rl:
            behavior = seq.behavior[start:start+length]
            memories.append(behavior[0][2])
            dst[:, 2:] = [item[:2] for item in behavior]
    hidden = (torch.as_tensor(np.stack(memories), device=device) if rl
              else torch.zeros(len(blocks), net.width, device=device))
    state, board, actions = batch_rows(rows, device)
    y, valid, old_logp, old_value = torch.from_numpy(targets).to(device).unbind(1)
    answer = torch.as_tensor(np.array([row[2] for row in rows], dtype=np.int64), device=device)
    active = valid * (actions[:, :, 1].count_nonzero(dim=1) > 1)
    choices = active.sum().clamp_min(1)
    with torch.set_grad_enabled(optimizer is not None):
        with torch.autocast(device.type, dtype=torch.bfloat16, enabled=amp):
            logits, value, belief, _ = net(state, board, actions, hidden=hidden)
        logp = logits.log_softmax(1)
        selected = logp.gather(1, answer[:, None]).squeeze(1)
        critic = ((value - y).square() * valid).sum() / valid.sum()
        entropy = -(logp.exp() * logp.masked_fill(~logp.isfinite(), 0.)).sum(1)
        if rl:
            # Full undiscounted outcome, relative to the acting seat's frozen
            # prediction. No artificial decay from repeated priority windows.
            advantage = y - old_value
            ratio = (selected - old_logp).exp()
            surrogate = torch.minimum(ratio * advantage, ratio.clamp(.8, 1.2) * advantage)
            policy = -((surrogate + .005 * entropy) * active).sum() / choices
            loss = policy + .25 * critic
        else:
            labels = np.full(belief.shape, -1, dtype=np.float32)
            for dst, row in zip(labels, rows):
                b = int(row[0])
                dst[:b] = row[-b:]
            labels = torch.from_numpy(labels).to(device)
            mask = (labels >= 0) * valid[:, None]
            auxiliary = F.binary_cross_entropy_with_logits(belief, labels.clamp_min(0), reduction='none')
            auxiliary = (auxiliary * mask).sum() / mask.sum().clamp_min(1)
            policy = -(selected * active).sum() / choices
            loss = policy + .1 * critic + .2 * auxiliary
        if optimizer is not None:
            optimizer.zero_grad(set_to_none=True)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=True)
            optimizer.step()
        hits = (selected >= logp.amax(1) - 1e-6).float() * active
        return torch.stack([active.sum(), hits.sum(), policy * active.sum(), valid.sum(),
                            critic * valid.sum(), (entropy * active).sum()]).detach()


def epoch(net, optimizer, sequences, args, rng, rl=False):
    net.train(optimizer is not None)
    amp = net.device.type == 'cuda' and torch.cuda.is_bf16_supported() and not rl
    metrics = torch.zeros(6, device=net.device, dtype=torch.float64)
    for i, chunk in enumerate(batches(sequences, args.length, args.batch, rng), 1):
        metrics += update(net, optimizer, chunk, args.length, rl, amp)
        if i % 250 == 0:
            print(f'  batch {i}, choices {int(metrics[0]):,}, loss {float(metrics[2]/metrics[0]):.4f}', flush=True)
    count, correct, policy, steps, critic, entropy = metrics.tolist()
    if not count:
        raise ValueError('No multi-option decisions')
    result = dict(steps=int(steps), choices=int(count), policy_loss=round(policy/count, 5),
                  value_mse=round(critic/steps, 5), entropy=round(entropy/count, 5))
    if not rl:
        result['teacher_top_score'] = round(correct/count, 5)
    return result
