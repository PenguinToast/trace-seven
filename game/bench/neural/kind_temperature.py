"""E1052. A training-only temperature on legal Runner action kinds.

For kind k with probability mass p_k, multiply every option in k by
p_k ** (1 / temperature - 1) before normalization. This leaves the
conditional distribution within a kind unchanged. Apply the same function
to collection, verified recovery and both PPO passes in any future trial.
Evaluation must use the ordinary logits. This file does not enable a trial.
"""
import math

import torch


def adjust(state, actions, logits, temperature):
    """Return masked FP32 logits on compact-9 menus, preserving the actor gradient."""
    if (state.dtype != torch.int32 or actions.dtype != torch.int32 or logits.dtype != torch.float32
            or logits.ndim != 2 or state.shape != (logits.shape[0], 48)
            or actions.shape != (*logits.shape, 36)):
        raise ValueError('Expected compact-9 integer inputs and masked FP32 logits')
    if not math.isfinite(temperature) or temperature < 1:
        raise ValueError('Expected a finite exploration temperature >= 1')
    if temperature == 1:
        return logits
    main = (state[:, 0] == 1) & (state[:, 1] == 1) & (state[:, 3] == 2) & (state[:, 24] == 0)
    kinds = actions[..., 1]
    legal = (kinds != 0) & torch.isfinite(logits)
    ids = torch.where(legal, kinds, 0).long()
    # Compute the logsumexp separately for each kind. Subtracting the
    # maximum of the entire menu could underflow a very unlikely kind.
    # Only the numerical stabilization is detached. The log mass remains
    # differentiable through all contributing actions.
    peak = logits.new_full((len(logits), 128), -torch.inf)
    peak.scatter_reduce_(1, ids, logits.detach().masked_fill(~legal, -torch.inf), reduce='amax')
    present = peak.isfinite()
    peak = peak.masked_fill(~present, 0)
    shifted = (logits - peak.gather(1, ids)).masked_fill(~legal, -torch.inf)
    weight = torch.zeros_like(peak).scatter_add_(1, ids, shifted.exp())
    log_mass = peak + weight.clamp_min(1.).log()
    # A rowwise constant cancels in the final softmax. Center the shift
    # on the largest kind, with a finite fallback for all-padding rows.
    largest = log_mass.masked_fill(~present, -torch.inf).amax(1, keepdim=True)
    shift = log_mass.gather(1, ids) - largest.nan_to_num(neginf=0)
    use = (main & (present.sum(1) > 1))[:, None] & legal
    return logits + torch.where(use, shift * (1./temperature - 1.), 0.)
