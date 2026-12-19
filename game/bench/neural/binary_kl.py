"""E563. Opt-in binary KL penalty for a private copy of the E549 learner.

Ship this module beside inject(original_learning_bytes). Set binary_kl=True
on the treatment's PPO arguments only. Keep behavior_kl as the sampled
diagnostic in both arms, including its original normalization and precision.
"""
from hashlib import sha256


ORIGINAL = '59d051d132b32e4b7ab4e4f98623aa9a080b1cb3487d23be28a9f06d92aa962c'


def selections(logp, answer, counts, active):
    """Gather both log probabilities in one pass through the readout's backward.

    E549 packs real moves in columns [0, count) and pads only on the right.
    Reuse the legal answer outside binary decisions, even for width-one batches.
    No ragged indices, masked -inf operands or device-to-host size queries.
    """
    import torch
    binary = (counts == 2) & (active != 0)
    other = torch.where(binary, 1 - answer, answer)
    chosen, alternative = logp.gather(1, torch.stack((answer, other), 1)).unbind(1)
    return chosen, alternative, binary


def exact(old_logp, chosen, alternative):
    """D(old || live) per binary decision, oriented by the recorded answer.

    The old policy is a fixed target. expm1 retains tiny residual mass when
    exp(old_logp) rounds to one. Read the live alternative directly because
    1-exp(chosen) can round to zero and lose its gradient. E549 returns FP32
    logits under autocast. Promote lower precision inputs here as well.
    """
    import torch
    old = old_logp.detach()
    if old.dtype in (torch.bfloat16, torch.float16):
        old = old.float()
    p, q = old.exp(), -old.expm1()
    # A zero-mass outcome contributes zero, including at either endpoint.
    # Both masks and the logarithm are independent of the live network.
    left = torch.where(p == 0, 0., old - chosen)
    right = torch.where(q == 0, 0., q.masked_fill(q == 0, 1.).log() - alternative)
    return p * left + q * right


def inject(data):
    """Adapt the sealed learning.py in memory, retaining the stock control."""
    if sha256(data).hexdigest() != ORIGINAL:
        raise ValueError('Changed E549 learner')
    text = data.decode()
    for old, new in (
        ('import hazard as flatline', 'import binary_kl as _binary_kl\nimport hazard as flatline'),
        ('critic_share=1., memory_credit=None, draw=None):',
         '''critic_share=1., memory_credit=None, draw=None, binary_kl=False):
    if type(binary_kl) is not bool or (binary_kl and not rl):
        raise ValueError('Binary KL requires PPO')'''),
        ('    active = valid * (actions[:, :, 1].count_nonzero(dim=1) > 1)',
         '''    counts = actions[:, :, 1].count_nonzero(dim=1)
    active = valid * (counts > 1)'''),
        ('        selected = logp.gather(1, answer[:, None]).squeeze(1)',
         '''        if binary_kl and kl_penalty:
            selected, alternative, binary = _binary_kl.selections(logp, answer, counts, active)
        else:
            selected = logp.gather(1, answer[:, None]).squeeze(1)'''),
        ('            drift = divergences.sum()',
         '''            if binary_kl and kl_penalty:
                drift = divergences.detach().sum()
                exact = _binary_kl.exact(old_logp, selected, alternative)
                divergences = torch.where(binary, exact, divergences)
                penalty = divergences.sum()
            else:
                penalty = drift = divergences.sum()'''),
        ('kl_penalty * drift / choices', 'kl_penalty * penalty / choices'),
        ('                          **(dict(draw=draw) if sampler is not None else {}))',
         '''                          binary_kl=getattr(args, 'binary_kl', False) if rl else False,
                          **(dict(draw=draw) if sampler is not None else {}))'''),
    ):
        if text.count(old) != 1:
            raise ValueError('Changed binary KL hook')
        text = text.replace(old, new)
    compile(text, 'learning.py', 'exec')
    return text.encode()
