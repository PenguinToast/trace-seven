"""A zero-initialized Runner policy residual for visible ICE and installed programs.

Matching types do not guarantee an affordable break. Bypass and all legal
alternatives remain available. The residual never filters a menu.
"""
import json
from pathlib import Path

import torch
from torch import nn

CATALOG = Path(__file__).resolve().parents[2] / 'data' / 'cards.json'
FEATURES = ('run_unmatched', 'run_matched', 'install_new_match', 'install_existing_match')


def _catalog(ids):
    prints = {c['id']: c for c in json.loads(CATALOG.read_text(encoding='utf8'))}
    rows = [[False] * 4]  # padding or unknown print
    for name in ids:
        c = prints[name]
        types = c['subtypes']
        # Match the narrow printed-text diagnostic. Do not treat "unless",
        # conditional ends or bioroid click breaks as plain stops.
        stop = c['type'] == 'ice' and 'bioroid' not in types and any(
            line.strip().lower() == '[subroutine] end the run.' for line in c['text'].splitlines())
        # Column order matches board[23:26], including multi-type ICE.
        matches = [c['type'] == 'program' and (kind in types or 'ai' in types)
                   for kind in ('fracter', 'decoder', 'killer')]
        rows.append([*matches, stop])
    return torch.tensor(rows, dtype=torch.bool)


class Routes(nn.Module):
    """Full v2 only. Reads seat observations, never the outcomes or the label tail."""
    def __init__(self, ids, scale=1.):
        super().__init__()
        if not 0 < scale <= 16.:
            raise ValueError('Expected a route logit scale in (0, 16]')
        self.scale = scale
        self.register_buffer('rules', _catalog(ids), persistent=False)
        self.weight = nn.Parameter(torch.zeros(len(FEATURES)))

    def features(self, state, board, actions):
        # Installed programs can be on their own or on a host. Exclude held
        # cards, suppressed pieces, both registrations and all remembered facts.
        zone = board[:, :, 1]
        active = (board[:, :, 19] & 2) == 0
        installed = active & ((zone == 13) | ((zone == 17) & (board[:, :, 26] == 1)))
        traits = self.rules[board[:, :, 0].long()]
        rig = (traits[:, :, :3] & installed.unsqueeze(-1)).any(1)

        links = board[:, :, 21].long()
        live = (active & (zone == 15) & (board[:, :, 5] == 1) & (board[:, :, 14] > 0)
                & (links > 0) & traits[:, :, 3])
        ice = (board[:, :, 23:26] != 0) & live.unsqueeze(-1)
        missing = ice.any(-1) & ~(ice & rig[:, None]).any(-1)
        # Reduce to two facts per destination. Zero links have no message;
        # sending them to their own row avoids a hot spot at index zero.
        messages = torch.stack((ice.any(-1), missing), -1).int()
        origin = torch.arange(board.size(1), device=board.device) + 1
        dest = torch.where(links > 0, links, origin)
        summary = messages.new_zeros((board.size(0), board.size(1) + 1, 2))
        summary.scatter_add_(1, dest.unsqueeze(-1).expand_as(messages), messages)
        target = actions[:, :, 3].long()
        defended, unmatched = (summary.gather(1, target.unsqueeze(-1).expand(-1, -1, 2)) > 0).unbind(-1)

        # Score only the actual destinations of basic runs and the program
        # the Runner could play from grip, never a future installation choice.
        runner = state[:, :1] == 1
        kind = actions[:, :, 1]
        run = runner & (kind == 3)
        source = actions[:, :, 2].long()
        install = runner & (kind == 4) & (source > 0) & (zone.gather(1, (source - 1).clamp_min(0)) == 6)
        program = self.rules[actions[:, :, 0].long(), :3]
        new = (program & (ice & missing.unsqueeze(-1)).any(1)[:, None]).any(-1)
        relevant = (program & ice.any(1)[:, None]).any(-1)
        return torch.stack((run & unmatched, run & defended & ~unmatched,
                            install & new, install & relevant & ~new), -1)

    def forward(self, state, board, actions):
        # PPO defaults to one raw logit. The isolated exploration fit
        # can use wider bounds, stored in the checkpoint configuration.
        shift = (32 * self.weight).tanh()
        if self.scale != 1.:
            shift = self.scale * shift
        return (self.features(state, board, actions) * shift).sum(-1)
