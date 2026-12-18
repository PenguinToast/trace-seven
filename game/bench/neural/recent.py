"""Causal attention over a seat's eight preceding encoded decisions.

History holds raw FP32 observations in oldest-first order. No learned keys
survive an optimizer step. A token records the previous action kind visible
at that decision, never its eventual answer or a pointer into another view.
"""
import re

import torch
from torch import nn
from torch.nn import functional as F


def check_native(spec, config, metadata):
    from model import COMPACT_PROFILES

    seed = metadata['recent_seed']
    boundary = metadata.get('resume')
    if (spec['version'] != 2 or spec.get('profile') not in COMPACT_PROFILES
            or metadata.get('profile') != spec['profile'] or 'relation_fork' in metadata
            or config.get('relation_attention') != 'recent' or metadata.get('teacher_free') is not True
            or type(seed) is not int or not 0 <= seed < 2**63
            or not isinstance(boundary, dict) or boundary.get('teacher_free') is not True
            or not isinstance(boundary.get('config'), dict)
            or type(boundary['config'].get('recent_seed')) is not int or boundary['config']['recent_seed'] != seed
            or not isinstance(boundary.get('initial_sha256'), str)
            or not re.fullmatch('[0-9a-f]{64}', boundary['initial_sha256'])):
        raise ValueError('Expected a matching compact Scratch Recent restart boundary')


class Recent(nn.Module):
    kind = 'recent'
    extra = 8 * 32

    def __init__(self, width):
        super().__init__()
        self.query = nn.Linear(width, 32, bias=False)
        self.kv = nn.Linear(32, 64, bias=False)
        self.recency = nn.Parameter(torch.randn(8, 32) * .1)
        self.out = nn.Linear(32, width, bias=False)
        nn.init.zeros_(self.out.weight)

    def forward(self, context, state, chosen, legal, history):
        n, seats = len(context), len(history)
        if (not seats or not n or n % seats or history.shape != (seats, self.extra)
                or history.dtype != torch.float32 or context.shape != (n, self.query.in_features)
                or state.shape != (n, 48) or chosen.shape != (n,)
                or legal.ndim != 2 or len(legal) != n or legal.dtype != torch.bool):
            raise ValueError('Expected one FP32 history per contiguous seat sequence')
        # Fields common to full and compact v2. Omit the local server index
        # (25), card identities, addresses and profile-specific annotations.
        now = torch.cat((state[:, :25].float(), state[:, 26:28].float(), state[:, 38:40].float(),
                         chosen[:, None].float(), legal.sum(1, keepdim=True).float(),
                         history.new_ones(n, 1)), dim=1)
        old = history.reshape(seats, 8, 32)
        old = old.masked_fill(old[:, :, -1:] != 1, 0)
        tape = torch.cat((old, now.view(seats, -1, 32)), dim=1)
        # Project once per decision. The window ending just before row t
        # contains [t-8, t), even for a single step or a short PPO tail.
        prior = tape[:, :-1]
        pairs = self.kv(prior.asinh().to(self.kv.weight.dtype))
        keys, values = pairs.unfold(1, 8, 1).transpose(-1, -2).reshape(n, 1, 8, 64).chunk(2, -1)
        keys = keys + self.recency.to(keys.dtype)
        valid = (prior[:, :, -1] == 1).unfold(1, 8, 1).reshape(n, 1, 1, 8)
        # An always-valid zero key and value make an empty history safe
        # without branching on device data or disconnecting any parameters.
        q = self.query(context)[:, None, None]
        result = F.scaled_dot_product_attention(
            q, F.pad(keys, (0, 0, 0, 1)), F.pad(values, (0, 0, 0, 1)), F.pad(valid, (0, 1), value=True))
        return self.out(result[:, 0, 0]), tape[:, -8:].reshape(seats, self.extra).contiguous()
