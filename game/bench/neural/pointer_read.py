"""Opt-in v2 PPO readout experiment. No policy or checkpoint settings.

configure(net, 'both') drops the full-board address padding and the dense
one-hot history multiply. 'pointers' and 'prior' isolate the two operations.
No gradients are shared across channels or between different observations.
"""

import torch


def configure(net, mode=None):
    if mode not in (None, 'pointers', 'prior', 'both') or (mode and not net.linked):
        raise ValueError('Expected a v2 pointer experiment or None')
    net._pointer_read = None
    if mode:
        net._pointer_read = (lookup if mode != 'prior' else None, previous if mode != 'pointers' else None)


def lookup(pieces, index):
    # Only address zero denotes an absent pointer. Keep negative and large
    # indices out of range, even when the next observation has a live row.
    null = index == 0
    slot = torch.where(null, 0, index - 1)
    rows = pieces.gather(1, slot.unsqueeze(-1).expand(-1, -1, pieces.size(2)))
    return rows.masked_fill_(null.unsqueeze(-1), 0)


def previous(pieces, prior):
    # TS encode2 and Rust tensor emit zone 22 at most once per observation.
    # Give each row a code in [B,2B) so any duplicate is rejected by gather
    # without reading a flag back to the CPU. No prior gives a zero vector.
    width = pieces.size(1)
    code = (prior * torch.arange(width, 2 * width, device=pieces.device)).sum(1, keepdim=True)
    selected = lookup(pieces, (code - (width - 1)).clamp_min_(0))
    # autocast rounds both operands of the original BMM. Only the selected
    # row needs this cast. Its backward restores the original piece dtype.
    if torch.is_autocast_enabled(pieces.device.type):
        selected = selected.to(torch.get_autocast_dtype(pieces.device.type))
    return selected
