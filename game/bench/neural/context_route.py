"""E785. Give the policy and mechanics readout priority at the shared context.

Only PPO backward changes. At a voluntary row remove the component of
the value gradient that would oppose the readout. The heads have already
received their ordinary gradients, before global clipping and AdamW.
"""
import torch


def merge(readout, value, voluntary):
    """Combine two context gradients, computing the projection in FP32."""
    ordinary = readout + value
    a, b = readout.float(), value.float()
    dot = (a*b).sum(1, keepdim=True)
    norm2 = a.square().sum(1, keepdim=True)
    conflict = voluntary[:, None] & (dot < 0) & (norm2 > 0)
    # Legal menus change between CUDA graph replays. Use only device
    # operations and retain the original sum exactly on unaffected rows.
    coefficient = dot / torch.where(conflict, norm2, 1.)
    routed = a + (b - a*coefficient)
    return torch.where(conflict, routed.to(ordinary.dtype), ordinary)


class _Route(torch.autograd.Function):
    @staticmethod
    def forward(ctx, context, voluntary):
        ctx.save_for_backward(voluntary)
        return context, context

    @staticmethod
    def backward(ctx, readout, value):
        voluntary, = ctx.saved_tensors
        return merge(readout, value, voluntary), None


def split(context, legal, enabled):
    """Return the unchanged readout and critic inputs in that order."""
    if (type(enabled) is not bool or context.ndim != 2 or not context.is_floating_point()
            or legal.ndim != 2 or legal.dtype != torch.bool or legal.device != context.device
            or context.shape[0] != legal.shape[0]):
        raise ValueError('Expected aligned context rows, boolean legal menus and a fixed routing arm')
    if not enabled:
        return context, context
    return _Route.apply(context, legal.count_nonzero(dim=1) > 1)
