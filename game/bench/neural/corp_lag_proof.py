"""Check E423's actor assignment separately from the two PPO exclusions."""
from hashlib import sha256
import json

import lagged_proof


def verify_rotation(label, index, seed, games, initial, prior, log):
    """Verify the E392 proof unchanged, then the narrower E423 dispatch.

    The authenticated worker checks dispatch on each accepted trajectory.
    Here we can reconstruct the prescribed slots, not the private logits.
    """
    if (type(log) is not list or len(log) not in (5, 6) or type(log[-4]) is not dict
            or type(log[-4].get('rotation')) is not dict):
        raise ValueError('Expected Corp-only rotation evidence')
    info = log[-4]['rotation'].copy()
    if info.pop('corp_rival_only', None) is not True:
        raise ValueError('Missing Corp-only treatment')
    dispatch = info.pop('dispatch_sha256', None)
    original = log.copy()
    original[-4] = dict(log[-4], rotation=info)
    evidence = lagged_proof.verify_rotation(label, index, seed, games, initial, prior, original)

    # Independently assign every other seat in the first quarter of
    # ranked games to the Corp clone. Masked Runners stay on the learner.
    order = sorted(range(games), key=lambda i: sha256(
        f'scratch-rotation-v1/{seed}/{index}/{i}'.encode()).digest())
    slots = [None] * games
    for i in order[:games//4:2]:
        slots[i] = 'corp'
    if dispatch != sha256(json.dumps(slots, separators=(',', ':')).encode()).hexdigest():
        raise ValueError('Changed Corp-only actor dispatch')
    return dict(evidence, dispatch_sha256=dispatch,
                rival_decisions=info['seats']['corp']['excluded'],
                current_excluded_decisions=info['seats']['runner']['excluded'])
