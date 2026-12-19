"""E548. Shift the first .20 actor bootstrap from v1 to v2 in both seats.

Use adjust(sequences, games, enabled) after learning.credit(seq, .8, .95)
on complete game pairs, before any PPO chunking. Both arms measure the
same alternative. Only the enabled arm replaces the actor advantages.
The operator can validate update receipts with check without importing Torch.
"""
from hashlib import sha256
import math
import re


MASS = .20
SIDES = ('corp', 'runner')
ORIGINAL = '353d235ebb84dfbb2eb60420378fa0efd2afa9142c9831e505bbee2bd3c760b2'
ENABLED = None


def require(ok, message):
    if not ok:
        raise ValueError(message)


def inject(raw):
    """Build an isolated worker from the authenticated E428 credit path."""
    require(sha256(raw).hexdigest() == ORIGINAL, 'Changed E428 credit implementation')
    anchor = '    # Preserve the original PPO input digest and separately hash the actual'
    text = raw.decode()
    require(text.count(anchor) == 1, 'Missing credit hook')
    text = text.replace(anchor, """    from second_value import adjust, ENABLED
    if (clock_info or standard or gru_width is not None or pump_spec is not None
            or masks or prior_returns is not None):
        raise ValueError('Expected unmodified two-seat credit')
    standard, clock_info['second_value'] = adjust(sequences, games, ENABLED, results=results)

""" + anchor)
    compile(text, 'native.py', 'exec')
    return text.encode()


def _seat(seq):
    """Reconstruct both ordinary returns before allowing a replacement."""
    import numpy as np
    n = len(seq.rows)
    require(n and type(seq.result) is int and seq.result in (-1, 1)
            and seq.behavior is not None and len(seq.behavior) == n and seq.value_weights is None
            and all(isinstance(a, np.ndarray) and a.dtype == np.float32 and a.shape == (n,)
                    and np.isfinite(a).all() for a in (seq.advantages, seq.returns)),
            'Invalid seat trajectory')
    header = np.asarray([r[:5] for r in seq.rows])
    require(header.shape == (n, 5) and header.dtype.kind in 'iu'
            and header[0, 4] in (0, 1) and np.all(header[:, 4] == header[0, 4])
            and np.all(header[:, 2] >= 0) and np.all(header[:, 2] < header[:, 1])
            and not np.any(header[:-1, 3]) and header[-1, 3] == seq.result,
            'Mixed seat, invalid action or incomplete game')
    # A near-certain sample is still a decision. Only the legal menu
    # length determines the voluntary clock, never logp or the action ID.
    voluntary = header[:, 1] > 1
    ordinary = np.empty_like(seq.advantages)
    targets = np.empty_like(seq.returns)
    shifted = seq.advantages.copy()
    actor = critic = v1 = v2 = seq.result
    for i in reversed(range(n)):
        old = seq.behavior[i][1]
        require(-1 <= old <= 1, 'Invalid frozen value')
        advantage = actor - old
        ordinary[i], targets[i] = advantage, critic
        if voluntary[i]:
            # Use the unrounded ordinary advantage, then store once in
            # FP32. Never propagate the shifted value into earlier rows.
            if v2 != v1:
                shifted[i] = float(advantage) + MASS * (v2 - v1)
            v2, v1 = v1, float(old)
            actor = old + .8 * advantage
            critic = old + .95 * (critic - old)
    require(np.array_equal(ordinary, seq.advantages) and np.array_equal(targets, seq.returns),
            'Expected ordinary .8 actor and .95 critic credit')
    # Preserve the actual baseline bytes even for equal signed zeros.
    same = shifted == seq.advantages
    shifted[same] = seq.advantages[same]
    return int(header[0, 4]), voluntary, shifted


def adjust(sequences, games, enabled, *, results=None):
    """Return the original actor arrays and per-seat counterfactual evidence."""
    import numpy as np
    require(type(enabled) is bool and type(games) is int and games > 0 and len(sequences) == 2*games
            and len({id(s) for s in sequences}) == 2*games and (results is None or len(results) == games),
            'Missing arm or incomplete games')
    original, replacements = [], []
    arms = {k: dict(rows=0, voluntary=0, active_games=0, terminal=0, changed=0, flips=0,
                    base_squared=0., shifted_squared=0., delta_squared=0.) for k in SIDES}
    digests = {k: (sha256(), sha256()) for k in SIDES}
    for j, seq in enumerate(sequences):
        side, use, alternative = _seat(seq)
        game = j//2
        if j % 2:
            other = sequences[j-1]
            require(other.rows[0][4] != side and other.result == -seq.result, 'Incomplete seat pair')
        if results is not None:
            require(results[game].get('i', game) == game
                    and results[game].get('winner') == SIDES[side if seq.result == 1 else 1-side],
                    'Wrong deal order or result')
        original.append(seq.advantages)
        replacements.append(alternative)
        arm = arms[SIDES[side]]
        a, b = seq.advantages[use].astype(float), alternative[use].astype(float)
        delta = b-a
        arm['rows'] += len(use)
        arm['voluntary'] += len(a)
        arm['active_games'] += int(bool(len(a)))
        arm['terminal'] += min(2, len(a))  # missing second estimate
        arm['changed'] += int(np.count_nonzero(delta))
        arm['flips'] += int(np.count_nonzero(a*b < 0))
        arm['base_squared'] += float(a @ a)
        arm['shifted_squared'] += float(b @ b)
        arm['delta_squared'] += float(delta @ delta)
        # Bind the clock, game boundaries and all rows, including forced
        # rows. Both arms retain these digests irrespective of the applied arm.
        header = np.asarray([game, side, len(use)], dtype='<i4')
        for digest, array in zip(digests[SIDES[side]], (seq.advantages, alternative), strict=True):
            digest.update(header)
            digest.update(use)
            digest.update(np.asarray(array, dtype='<f4', order='C'))
    for side, (base, shifted) in digests.items():
        arms[side].update(base_sha256=base.hexdigest(), shifted_sha256=shifted.hexdigest())
    # A rejected late game must leave even the first actor array untouched.
    if enabled:
        for seq, array in zip(sequences, replacements, strict=True):
            seq.advantages = array
    return original, dict(enabled=enabled, mass=MASS, games=games, **arms)


def _digest(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value)


def check(update, enabled):
    """Bind continuation and offline reports to their assigned treatment."""
    info = update.get('second_value')
    require(type(enabled) is bool and type(info) is dict and info.keys() == {'enabled', 'mass', 'games', *SIDES}
            and info['enabled'] is enabled and info['mass'] == MASS and update.get('teacher_free') is True
            and type(info['games']) is int and type(update.get('games')) is int
            and info['games'] == update['games'] > 0 and type(update.get('decisions')) is int
            and not {'paired_actor', 'robust_actor', 'runner_critic', 'decision_critic',
                     'uncertainty_gae', 'actor_mix', 'runner_trace'} & update.keys(), 'Wrong actor treatment')
    counts = ('rows', 'voluntary', 'active_games', 'terminal', 'changed', 'flips')
    energy = ('base_squared', 'shifted_squared', 'delta_squared')
    for side in SIDES:
        arm = info[side]
        require(type(arm) is dict and arm.keys() == {*counts, *energy, 'base_sha256', 'shifted_sha256'}
                and all(type(arm[k]) is int and arm[k] >= 0 for k in counts)
                and all(type(arm[k]) is float and 0 <= arm[k] and math.isfinite(arm[k]) for k in energy),
                'Missing second-value evidence')
        n, active, changed = arm['voluntary'], arm['active_games'], arm['changed']
        require(active <= info['games'] <= arm['rows'] and (active > 0) == (n > 0)
                and active <= arm['terminal'] <= min(2*active, n) and n <= arm['rows']
                and (arm['terminal'] > active) == (n > active)
                and arm['flips'] <= changed <= n-active
                and max(arm['base_squared'], arm['shifted_squared']) <= 4*n
                and arm['delta_squared'] <= changed*(2*MASS+1e-6)**2
                and _digest(arm['base_sha256']) and _digest(arm['shifted_sha256'])
                and (arm['base_sha256'] != arm['shifted_sha256']) == (changed > 0) == (arm['delta_squared'] > 0),
                'Inconsistent '+side+' second-value evidence')
    require(sum(info[k]['voluntary'] for k in SIDES) == update['decisions'], 'Incomplete decision coverage')
    raw, actual = update.get('baseline_behavior_sha256'), update.get('behavior_sha256')
    changed = any(info[k]['changed'] for k in SIDES)
    require(_digest(raw) and _digest(actual) and (raw != actual) == (enabled and changed),
            'Changed or missing actor digest')
    return raw
