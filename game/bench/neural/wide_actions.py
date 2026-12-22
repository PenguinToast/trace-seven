"""E1405. Bound dynamic action padding without splitting any game's menu."""
from dataclasses import dataclass
from struct import unpack_from

import torch
import torch.nn.functional as F

from checkpoint_window import require

# The 384-slot workload ordinarily captures menus up to 64. Keep the common path intact.
LIMIT = 384 * 64


@dataclass(frozen=True)
class Tile:
    start: int
    stop: int
    width: int

    @property
    def area(self):
        return (self.stop-self.start)*self.width


def tiles(counts, limit=LIMIT):
    """Separate unusually wide menus, preserving row order and every action.

    A single menu can exceed the budget. Always evaluate it intact.
    """
    require(type(limit) is int and limit > 0 and len(counts) and
            all(type(n) is int and n > 0 for n in counts), 'Invalid action sizes')
    n = len(counts)
    if n*max(counts) <= limit:
        return [Tile(0, n, max(counts))]
    result = []
    width = start = 0
    for i, count in enumerate(counts):
        # Consecutive normal rows share a rectangle. Avoid increasing
        # their width when a large query appears in the middle.
        switch = (width*n > limit) != (count*n > limit)
        if start < i and (switch or (i-start+1)*max(count, width) > limit):
            result.append(Tile(start, i, width))
            start, width = i, 0
        width = max(width, count)
    if start != n:
        result.append(Tile(start, n, width))
    return result


def counts_for(batch):
    return [unpack_from('<h', item['row'], 2)[0] for item in batch]


def forward(net, inputs, counts, *, limit=LIMIT):
    """Only for uncaptured inference on independent, validated seat rows.

    The caller owns autocast and packs once. Do not mutate the driver's
    histories until all pieces have succeeded. Shorten only the right pad.
    """
    state, board, actions, hidden = inputs
    require(torch.is_inference_mode_enabled() and not net.training and
            len(counts) == len(state) == len(board) == len(actions) == len(hidden)
            and len(counts) and actions.shape[1] == max(counts), 'Expected complete eager frame')
    parts = tiles(counts, limit)
    if len(parts) == 1:
        return net(*inputs)
    # The compact wire puts the legal ordinals first. Do not trust a
    # shortened menu length even if another row sets the correct maximum.
    expected = torch.tensor(counts, device=actions.device)[:, None]
    mask = torch.arange(actions.shape[1], device=actions.device) < expected
    torch._assert_async((mask == (actions[:, :, 1] != 0)).all(), 'Changed legal ordinals')
    columns = []
    for part in parts:
        window = slice(part.start, part.stop)
        local = actions[window, :part.width]
        logits, value, belief, memory = net(state[window], board[window], local, hidden[window])
        require(logits.shape == local.shape[:2], 'Truncated legal menu')
        columns.append((F.pad(logits, (0, actions.size(1)-part.width), value=-torch.inf),
                        value, belief, memory))
    return tuple(None if all(x is None for x in values) else torch.cat(values)
                 for values in zip(*columns, strict=True))
