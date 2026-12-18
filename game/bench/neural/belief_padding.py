"""Offline CPU proof for spreading catalogue padding under masked belief BCE.

Only learning.update may consume these predictions. Differentiating arbitrary
belief scores (especially on empty slots) would invalidate the optimization.
No labels enter the policy. The production model and trainer stay unchanged.
"""
from contextlib import ExitStack
from types import SimpleNamespace
from unittest.mock import patch

import torch

import learning
from model import Policy
from resident import Resident


def _validate(cache, blocks, batch):
    """Check actual dense gathers against physical counts, including tail repeats."""
    (_, board, actions), _, targets, answer, _, _, labels = batch
    ids = [cache.index[id(seq), start] for seq, start in blocks]
    info = cache.info[cache.rows[ids].flatten()]
    n, a = info[:, 1:2], info[:, 3:4]
    for data, count, cols in ((board, n, slice(20, 22)), (actions, a, slice(2, 4))):
        pad = torch.arange(data.size(1)) >= count
        if not torch.equal(data[:, :, 1] == 0, pad) or data[pad].any():
            raise ValueError('Noncanonical zero zone or action kind')
        links = data[:, :, cols]
        if (links < 0).any() or (links > n[:, :, None]).any():
            raise ValueError('Pointer leaves the physical board')
    if (answer < 0).any() or (answer >= a[:, 0]).any():
        raise ValueError('Recorded action points to padding')
    if labels is not None:
        masked = (board[:, :, 1] == 0) | (targets[:, 1:2] == 0)
        if (labels[masked] != -1).any() or not (labels >= 0).any():
            raise ValueError('Expected masked belief labels on padding and tails')


def masked_update(net, optimizer, blocks, resident, *, bonus=.003, kl_penalty=.2):
    """Run one ordinary CPU PPO update in a private, single-threaded experiment."""
    if (type(net) is not Policy or not net.training or not net.linked or 'profile' in net.spec
            or net.device.type != 'cpu' or net._index_mode != 'dense' or net._pack_moves
            or net.relation is not None or net.routes is not None or net.action_attention is not None
            or type(resident) is not Resident or resident.device.type != 'cpu' or resident.labels is None
            or resident.share_board or resident.bound_links or resident._counts is not None
            or getattr(resident, 'shared_registration', 0) or optimizer is None):
        raise ValueError('Require ordinary full-v2 CPU PPO with dense belief-supervised Resident')

    def gather(group, length, beliefs):
        batch = resident.gather(group, length, beliefs)
        _validate(resident, group, batch)
        return batch

    # Reuse the exact padding route and its detached dummy catalogue entries.
    # Capture just the two tensors the ordinary shared belief head consumes.
    # No extra model pass and no changes to the PPO loss or AdamW sequencing.
    original = net.forward

    def forward(*args, compute_belief, **kw):
        if not compute_belief:
            return original(*args, compute_belief=False, **kw)
        features = []

        def remember(module, inputs, output):
            features.append(output)

        with net.local_norm.register_forward_hook(remember), net.context.register_forward_hook(remember):
            prediction = original(*args, compute_belief=False, **kw)
        pieces, context = features
        belief = net.belief(pieces + context[:, None]).squeeze(2).float()
        return (*prediction[:2], belief, *prediction[3:])

    checked = SimpleNamespace(gather=gather, readout_layout=resident.readout_layout)
    with patch.object(net, '_index_mode', 'padding'), patch.object(net, 'forward', forward):
        return learning.update(net, optimizer, blocks, resident.length, rl=True, amp=False,
                               bonus=bonus, kl_penalty=kl_penalty, beliefs=True, resident=checked)


def capture_update(net, opt, blocks, cache, *, candidate):
    raw, outputs, indices = {}, [], []

    def capture(name):
        def record(grad):
            raw[name] = grad.clone()
        return record

    def inspect(module, inputs, prediction):
        outputs.extend(x.detach() for x in prediction if x is not None)
        if prediction[2] is not None:
            prediction[2].register_hook(capture('belief_scores'))

    def save(tensor):
        if tensor.ndim == 2 and tensor.dtype in (torch.int32, torch.int64):
            indices.append(tensor.detach())
        return tensor

    with ExitStack() as stack:
        stack.enter_context(net.register_forward_hook(inspect))
        stack.enter_context(torch.autograd.graph.saved_tensors_hooks(save, lambda t: t))
        for name, p in net.named_parameters():
            stack.enter_context(p.register_hook(capture(name)))
        if candidate:
            stats = masked_update(net, opt, blocks, cache)
        else:
            stats = learning.update(net, opt, blocks, cache.length, True, False, bonus=.003, kl_penalty=.2,
                           beliefs=True, resident=cache)
    return (stats, outputs, raw), indices
