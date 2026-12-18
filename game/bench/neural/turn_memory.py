"""Standalone alternative to Recent with the same projections and seat state.

Keep the newest four records verbatim. In the older prefix keep the last
record of each of the four most recent distinct turn numbers, oldest first.
A turn starts on Corp's turn and includes Runner's. The fourth-newest prompt
and the newest archive entry can legitimately belong to the same turn.

Use a fresh zero history per seat and game. Carry only states produced with
this selection rule. A driver must pin the rule separately from the weights.
"""
import torch
from torch.nn import functional as F

from recent import Recent


def _windows(tape):
    """One-based token indices for each read and the final state. Zero is null."""
    # Each row of the tape starts with the incoming 4+4 history. For the
    # first read the older prefix ends at index 3. After one decision it
    # ends at 4, and so on. State word 2 is the raw monotone turn from
    # encode.ts / tensor.rs, before asinh. Zero is a real mulligan turn.
    positions = torch.arange(1, tape.size(1) + 1, device=tape.device)
    indices = torch.where(tape[:, :, -1] == 1, positions, 0)
    turns = tape[:, :-4, 2]
    # previous[j] points to the last prompt strictly before j's turn.
    # A boundary only enters the prefix scan at the first row of the new
    # turn, so replacing any later observations cannot change this read.
    ends = torch.where(turns[:, 1:] != turns[:, :-1], indices[:, :-5], 0)
    previous = F.pad(ends.cummax(1).values, (2, 0))
    archive = [indices[:, 3:-4]]
    for _ in range(3):
        archive.append(previous.gather(1, archive[-1]))
    recent = indices[:, 4:].unfold(1, 4, 1)
    return torch.cat((torch.stack(archive[::-1], dim=-1), recent), dim=-1)


def _read(table, index):
    return F.pad(table, (0, 0, 1, 0)).gather(
        1, index.reshape(len(table), -1, 1).expand(-1, -1, table.size(2)))


class TurnMemory(Recent):
    """Use in place of Recent for an isolated comparison. No learner registration."""

    kind = 'turn_memory'

    def forward(self, context, state, chosen, legal, history):
        n, seats = len(context), len(history)
        if n == seats:
            # The incoming state is already selected. Only the eviction
            # rule differs from Recent when advancing by one observation.
            delta, shifted = super().forward(context, state, chosen, legal, history)
            old = history.reshape(seats, 8, 32)
            replace = ((old[:, 3, -1] == 1) & (old[:, 4, -1] == 1)
                       & (old[:, 3, 2] == old[:, 4, 2]))
            prefix = old[:, :3].masked_fill(old[:, :3, -1:] != 1, 0)
            head = torch.where(replace[:, None], prefix.flatten(1), shifted[:, :96])
            return delta, torch.cat((head, shifted[:, 96:]), 1)

        if (not seats or not n or n % seats or history.shape != (seats, self.extra)
                or history.dtype != torch.float32 or context.shape != (n, self.query.in_features)
                or state.shape != (n, 48) or chosen.shape != (n,)
                or legal.ndim != 2 or len(legal) != n or legal.dtype != torch.bool):
            raise ValueError('Expected one FP32 history per contiguous seat sequence')
        now = torch.cat((state[:, :25].float(), state[:, 26:28].float(), state[:, 38:40].float(),
                         chosen[:, None].float(), legal.sum(1, keepdim=True).float(),
                         history.new_ones(n, 1)), dim=1)
        old = history.reshape(seats, 8, 32)
        tape = torch.cat((old.masked_fill(old[:, :, -1:] != 1, 0), now.view(seats, -1, 32)), 1)
        windows = _windows(tape)
        index = windows[:, :-1]
        # Recompute each key/value once with the current parameters, even
        # when many reads reuse a single observation from an earlier turn.
        pairs = self.kv(tape[:, :-1].asinh().to(self.kv.weight.dtype))
        keys, values = _read(pairs, index).reshape(n, 1, 8, 64).chunk(2, -1)
        keys = keys + self.recency.to(keys.dtype)
        valid = index.reshape(n, 1, 1, 8) != 0
        q = self.query(context)[:, None, None]
        result = F.scaled_dot_product_attention(
            q, F.pad(keys, (0, 0, 0, 1)), F.pad(values, (0, 0, 0, 1)), F.pad(valid, (0, 1), value=True))
        return self.out(result[:, 0, 0]), _read(tape, windows[:, -1]).reshape(seats, self.extra)
