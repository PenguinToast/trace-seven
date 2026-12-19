"""Bounded exploration on the E428 training path, including repaired games.

Package inject(name, data) for both ORIGINAL files, and this module beside
them. In the native child, wrap the whole run (collection and both epochs)
in tail_policy.training(enabled=treatment). Evaluation keeps the raw policy.
No torch import is required on the packaging or control path.
"""
from contextlib import contextmanager
from contextvars import ContextVar
from hashlib import sha256


ORIGINAL = {
    'arena.py': 'aea345027a041a9cb2f6ba09296583b6311a41c7530e125829c0722bca2edd81',
    'learning.py': '59d051d132b32e4b7ab4e4f98623aa9a080b1cb3487d23be28a9f06d92aa962c',
}
_active = ContextVar('tail_policy', default=False)


@contextmanager
def training(enabled=True):
    """Scope the switch to this worker, even if invoked through a script alias."""
    import tail_policy

    if type(enabled) is not bool:
        raise ValueError('Expected a boolean training setting')
    token = tail_policy._active.set(enabled)
    try:
        yield
    finally:
        tail_policy._active.reset(token)


def logits(scores, enabled=True):
    """Transform FP32 gaps beyond log(50 * legal options), respecting -inf masks.

    For gap g > k return max - k - log(1 + g - k). This meets the
    identity with unit slope, stays ordered and gives each tail option
    less than 1/(50*A) mass relative to a maximum. The normalizer can
    change even for leading choices. amax shares the gradient across ties.
    """
    import torch

    if (type(enabled) is not bool or scores.ndim != 2 or not scores.size(1)
            or not scores.is_floating_point()):
        raise ValueError('Expected floating menu logits and a boolean setting')
    z = scores.float()
    if not enabled:
        return z
    mask = z.isneginf()
    count = (~mask).sum(1, keepdim=True, dtype=torch.float32)
    k = (count.clamp_min(1.) * 50.).log()
    top = z.amax(1, keepdim=True).masked_fill(count == 0, 0.)
    excess = (top - z - k).masked_fill(mask, 0.)
    compressed = top - k - excess.clamp_min(0.).log1p()
    return torch.where(excess > 0., compressed, z).masked_fill(mask, -torch.inf)


def log_probs(scores, enabled=True):
    """True sampling and PPO log probabilities. Empty padding rows have no mass."""
    import torch

    z = logits(scores, enabled)
    empty = z.isneginf().all(1, keepdim=True)
    return z.masked_fill(empty, 0.).log_softmax(1).masked_fill(empty, -torch.inf)


def inject(name, data):
    """Apply once, to the exact E428 sources only. Keep every stock fallback."""
    if name not in ORIGINAL or sha256(data).hexdigest() != ORIGINAL[name]:
        raise ValueError(f'Expected original E428 {name}')
    edits = {
        'arena.py': (
            ('    scores = torch.cat((logits.float().log_softmax(dim=-1), values[:, None], hidden), dim=1)',
             """    import tail_policy
    logp = tail_policy.log_probs(logits) if tail_policy._active.get() else logits.float().log_softmax(dim=-1)
    scores = torch.cat((logp, values[:, None], hidden), dim=1)"""),
            ('            scores = scores.log_softmax(dim=-1)',
             """            import tail_policy
            scores = (tail_policy.log_probs(scores) if keep and tail_policy._active.get()
                      else scores.log_softmax(dim=-1))""")),
        'learning.py': (
            ('        logp = logits.log_softmax(1)',
             """        import tail_policy
        logp = tail_policy.log_probs(logits) if rl and tail_policy._active.get() else logits.log_softmax(1)"""),),
    }
    source = data.decode()
    for old, new in edits[name]:
        if source.count(old) != 1:
            raise ValueError(f'Missing or ambiguous {name} tail hook')
        source = source.replace(old, new)
    compile(source, name, 'exec')
    return source.encode()
