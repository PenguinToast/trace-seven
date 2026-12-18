"""Optional local messages between projected v2 board rows."""
import json

import torch
from torch import nn
from torch.nn import functional as F


class RegisteredDeckContext(nn.Module):
    """Mix the two public registrations before the policy reads the current decision.

    Each row is one design. The embeddings already contain the visible copy
    count. The two modes vary only the weight assigned to that row when
    pooling. Corp and Runner always occupy different halves of the input.
    """

    def __init__(self, width, kind):
        super().__init__()
        if kind not in ('designs', 'copies'):
            raise ValueError('Unknown registered deck weighting')
        self.kind = kind
        self.mix = nn.Linear(2 * width, 32, bias=False)
        self.out = nn.Linear(32, width, bias=False)
        nn.init.zeros_(self.out.weight)

    def pool(self, pieces, board):
        # Read the whole restored board. The shared prefix can stop midway
        # through the second list when the minibatch has different decks.
        zones = board[:, :, 1]
        weight = torch.stack((zones == 1, zones == 2), dim=1).float()
        if self.kind == 'copies':
            weight = weight * board[:, None, :, 4]
        weight = weight / weight.sum(-1, keepdim=True).clamp_min(1)
        return torch.bmm(weight.to(pieces.dtype), pieces)

    def forward(self, pieces, board):
        merged = self.pool(pieces, board).flatten(1)
        return self.out(F.gelu(self.mix(merged))).unsqueeze(1)


class RelationAttention(nn.Module):
    """A single small attention head over each observation's public links."""

    def __init__(self, width, kind, ids, catalogue):
        super().__init__()
        if kind not in ('server', 'breaker'):
            raise ValueError(f'Unknown relation attention {kind!r}')
        self.kind = kind
        if kind == 'breaker':
            prints = json.loads(catalogue.read_text(encoding='utf8'))
            # Only the printed subtype, already present in Policy.prints.
            breakers = {c['id'] for c in prints if c['side'] == 'runner' and 'icebreaker' in c['subtypes']}
            self.register_buffer('breakers', torch.tensor([False] + [i in breakers for i in ids]), persistent=False)
        self.qkv = nn.Linear(width, 3 * 32, bias=False)
        self.out = nn.Linear(32, width, bias=False)
        nn.init.zeros_(self.out.weight)

    def forward(self, pieces, board):
        zone = board[:, :, 1]
        if self.kind == 'server':
            # Links reference the original one-based summary slot. Subroutine
            # and prompt facts can also have a server link but are not pieces.
            # The encoded piece already carries the visible position on its server.
            link = board[:, :, 21]
            summary = zone == 14
            slots = torch.arange(1, 1 + board.size(1), device=board.device)
            member = (zone >= 15) & (zone <= 17) & F.pad(summary, (1, 0)).gather(1, link.long())
            source = target = torch.where(summary, slots, link * member)
        else:
            # A held card is not installed. Compact rows without a hosted
            # status cannot certify this either. Every ice position remains
            # visible even if its print is unknown (index zero).
            installed = (zone == 13) | ((zone == 17) & (board[:, :, 26] == 1))
            breaker = installed & self.breakers[board[:, :, 0].long()]
            source = (zone == 15).int() - breaker.int()
            target = -source
        allowed = source[:, :, None] == target[:, None, :]
        allowed &= (source != 0)[:, :, None]
        # A fixed zero key/value lets even a singleton interaction depend on
        # the query and makes every empty row safe, including CUDA graph pads.
        q, k, v = self.qkv(pieces).chunk(3, -1)
        result = F.scaled_dot_product_attention(
            q[:, None], F.pad(k[:, None], (0, 0, 0, 1)), F.pad(v[:, None], (0, 0, 0, 1)),
            F.pad(allowed[:, None], (0, 1), value=True))
        return self.out(result.squeeze(1))
