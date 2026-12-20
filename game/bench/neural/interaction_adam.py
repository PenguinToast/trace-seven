"""Extend an already verified warm AdamW group once, before graph capture."""
from math import isfinite


def append_interaction(model, opt, gain):
    """Preserve parent slots and bias-correction age. Start only the new moments at zero.

    Call after ordinary parent restoration. A resumed interaction checkpoint
    already has the parameter and must use the normal strict restore instead.
    """
    import torch

    if (type(gain) is not float or not isfinite(gain) or gain <= 0
            or model.interaction is not None or 'interaction_gain' in model.config
            or not isinstance(opt, torch.optim.AdamW) or len(opt.param_groups) != 1
            or opt.param_groups[0]['amsgrad']):
        raise ValueError('Expected an unextended warm AdamW parent and positive interaction gain')
    params = opt.param_groups[0]['params']
    before = list(model.named_parameters())
    if not before or [id(p) for p in params] != [id(p) for _, p in before]:
        raise ValueError('Changed warm parameter order')
    # The warm Scratch objective trains mechanics but leaves belief unused.
    expected = {p for name, p in before if not name.startswith('belief.')}
    if not expected or opt.state.keys() != expected:
        raise ValueError('Incomplete warm optimizer state')
    clock = None
    for p, slot in opt.state.items():
        if (set(slot) != {'step', 'exp_avg', 'exp_avg_sq'}
                or any(not isinstance(slot[k], torch.Tensor) or slot[k].shape != p.shape
                       or slot[k].dtype != p.dtype or slot[k].device != p.device
                       for k in ('exp_avg', 'exp_avg_sq'))):
            raise ValueError('Changed warm AdamW moments')
        step = slot['step']
        if (not isinstance(step, torch.Tensor) or step.ndim or not step.is_floating_point()
                or not float(step).is_integer() or step.item() <= 0
                or (clock is not None and not torch.equal(clock, step))):
            raise ValueError('Changed warm AdamW age')
        clock = step

    config = dict(model.config, interaction_gain=gain)
    ref = params[0]
    with torch.random.fork_rng(devices=[ref.device] if ref.is_cuda else []):
        model.enable_interaction(gain)
    after = list(model.named_parameters())
    if (model.config != config or len(after) != len(before)+1
            or [(k, id(p)) for k, p in after[:-1]] != [(k, id(p)) for k, p in before]
            or after[-1][0] != 'interaction.weight'):
        raise ValueError('Expected only a trailing interaction weight')
    weight = after[-1][1]
    if (weight.shape != (2, model.width) or weight.device != ref.device or weight.dtype != ref.dtype
            or not weight.requires_grad or weight.grad is not None or torch.count_nonzero(weight).item()):
        raise ValueError('Expected a trainable zero interaction weight')
    # A new group would change both the saved optimizer layout and resume checks.
    state = dict(step=clock.detach().clone(), exp_avg=torch.zeros_like(weight),
                 exp_avg_sq=torch.zeros_like(weight))
    params.append(weight)
    opt.state[weight] = state
