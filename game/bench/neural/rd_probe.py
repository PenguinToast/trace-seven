"""Frozen-policy sensitivity to repeated R&D runs on a known non-agenda."""
import json
import math
from pathlib import Path

import torch


def repeats(state, board, actions, nonagenda):
    # v2 retains the Runner's ordered memory separately from both lists and
    # from the other seat's hand. Position one is explicit. Missing and
    # filtered earlier slots never promote a later known card to the top.
    known = ((board[:, :, 1] == 19) & (board[:, :, 3] == 1)
             & nonagenda[board[:, :, 0].long()]).any(1)
    # Only after an earlier R&D success this turn. Even then, suppressing a
    # repeat may miss useful effects or extra accesses. That's what we test.
    eligible = ((state[:, 0] == 1) & (state[:, 1] == 1) & (state[:, 3] == 2)
                & (state[:, 24] == 0) & (state[:, 30] == 1) & known)
    dest = actions[:, :, 3].long()
    rd = (board[:, :, 1] == 14) & (board[:, :, 11] == 1) & (board[:, :, 4] == 0)
    return (eligible[:, None] & (actions[:, :, 1] == 3) & (dest > 0)
            & rd.gather(1, (dest-1).clamp_min(0)))


class RepeatProbe(torch.nn.Module):
    def __init__(self, policy, penalty):
        super().__init__()
        self.policy = policy
        self.spec, self.width, self.device = policy.spec, policy.width, policy.device
        if self.spec.get('profile') or self.spec['version'] != 2 or not math.isfinite(penalty) or penalty < 0:
            raise ValueError('Expected full v2 and a finite nonnegative penalty')
        self.penalty = penalty
        catalog = Path(__file__).resolve().parents[2] / 'data' / 'cards.json'
        types = {c['id']: c['type'] for c in json.loads(catalog.read_text(encoding='utf8'))}
        table = [False] + [types[k] != 'agenda' for k in self.spec['cardIds']]
        self.register_buffer('nonagenda', torch.tensor(table, device=self.device))

    def forward(self, state, board, actions, hidden):
        logits, *rest = self.policy(state, board, actions, hidden=hidden)
        adjust = repeats(state, board, actions, self.nonagenda)
        return logits - self.penalty * adjust, *rest
