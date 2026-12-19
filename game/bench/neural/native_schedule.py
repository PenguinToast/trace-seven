"""Per-round settings for audited two-pass Scratch PPO. Round indices are global."""
from contextlib import contextmanager

import torch

from benchmark_prefill import prefill
from learning import DEFAULT_MECHANICS_WEIGHT


def validate(args):
    rounds = getattr(args, 'conversion_rounds', 0)
    if hasattr(args, 'conversion_rounds') and (
            type(rounds) is not int or not 0 < rounds < args.iterations or args.lr != 3e-6):
        raise ValueError('Use --lr 3e-6 and 0 < --conversion-rounds < --iterations')
    if hasattr(args, 'ppo_no_prefill') and (args.ppo_no_prefill is not True
            or not args.resident or not getattr(args, 'catalogue_padding', False)):
        raise ValueError('--ppo-no-prefill requires resident PPO and catalogue padding')
    if (args.epochs != 2 or args.audit_workers <= 0 or args.reference or args.pump_gae
            or args.action_attention_lr is not None or args.mechanics_weight != DEFAULT_MECHANICS_WEIGHT
            or any(hasattr(args, k) for k in ('recent_seed', 'paired_actor', 'decision_critic',
                                              'robust_actor', 'uncertainty_gae'))):
        raise ValueError('Expected ordinary two-pass audited Scratch PPO')


def settings(args, iteration):
    return dict(effective_lr=1e-5 if iteration < getattr(args, 'conversion_rounds', 0) else args.lr,
                ppo_no_prefill=getattr(args, 'ppo_no_prefill', False))


@contextmanager
def epoch_scope(opt, *, effective_lr, ppo_no_prefill):
    """Use the scheduled rate after the queue's lazy AdamW restore, never in a checkpoint."""
    group, = opt.param_groups
    base = group['lr']
    stepped = False

    def set_rate(optimizer, args, kwargs):
        nonlocal stepped
        # queue_native may replace the parameter group inside the first epoch.
        current, = optimizer.param_groups
        if current['lr'] != (effective_lr if stepped else base):
            raise RuntimeError('Unexpected PPO learning rate')
        current['lr'] = effective_lr
        stepped = True

    hook = opt.register_step_pre_hook(set_rate)
    try:
        with prefill(False if ppo_no_prefill else None):
            try:
                yield
            finally:
                if ppo_no_prefill and (not torch.are_deterministic_algorithms_enabled()
                                       or torch.is_deterministic_algorithms_warn_only_enabled()):
                    torch.use_deterministic_algorithms(True)
                    raise RuntimeError('PPO changed deterministic algorithms')
            if ppo_no_prefill and torch.utils.deterministic.fill_uninitialized_memory:
                raise RuntimeError('PPO changed memory prefill')
            if not stepped or opt.param_groups[0]['lr'] != effective_lr:
                raise RuntimeError('Missing scheduled PPO step')
    finally:
        hook.remove()
        opt.param_groups[0]['lr'] = base
