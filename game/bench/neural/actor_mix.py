"""E465. Keep a small, fixed share of the terminal outcome in Runner actor credit.

The training process chooses its arm once before running the pinned native
worker. No actor input, critic target, sampling code or evaluation path changes.
"""
from hashlib import sha256
import math
import re


MASS = .05
GAIN = .905
ORIGINAL = '353d235ebb84dfbb2eb60420378fa0efd2afa9142c9831e505bbee2bd3c760b2'
ENABLED = None


def require(ok, message):
    if not ok:
        raise ValueError(message)


def inject(raw):
    """Hook E428 after complete-seat credit, before either PPO digest is built."""
    require(sha256(raw).hexdigest() == ORIGINAL, 'Changed E428 credit implementation')
    anchor = '    # Preserve the original PPO input digest and separately hash the actual'
    text = raw.decode()
    require(text.count(anchor) == 1, 'Missing credit hook')
    text = text.replace(anchor, """    from actor_mix import adjust, ENABLED
    if (clock_info or standard or gru_width is not None or pump_spec is not None
            or masks or prior_returns is not None):
        raise ValueError('Expected unmodified two-seat credit')
    standard, clock_info['actor_mix'] = adjust(sequences, games, ENABLED)

""" + anchor)
    compile(text, 'native.py', 'exec')
    return text.encode()


def adjust(sequences, games, enabled):
    """Retain the FP32 baseline arrays for hashing. Only replace voluntary Runner entries."""
    import numpy as np

    require(type(enabled) is bool and games > 0 and len(sequences) == 2 * games,
            'Missing arm or incomplete games')
    original, seats = [], [0, 0]
    rows = count = changed = flips = ends = 0
    before = after = 0.
    for seq in sequences:
        n = len(seq.rows)
        require(n and seq.result in (-1, 1) and len(seq.behavior) == n and seq.value_weights is None
                and seq.advantages.dtype == np.float32 and seq.advantages.shape == (n,)
                and np.isfinite(seq.advantages).all(), 'Invalid base trajectory')
        side = int(seq.rows[0][4])
        require(side in (0, 1) and all(int(r[4]) == side for r in seq.rows), 'Mixed seat history')
        seats[side] += 1
        original.append(seq.advantages)
        if side == 0:
            continue
        use = np.fromiter((r[1] > 1 for r in seq.rows), dtype=bool, count=n)
        values = np.fromiter((t[1] for t in seq.behavior), dtype=float, count=n)[use]
        a = seq.advantages[use].astype(float)
        b = (GAIN * ((1-MASS)*a + MASS*(seq.result-values))).astype(np.float32)
        require(np.isfinite(b).all(), 'Nonfinite Runner actor credit')
        rows += n
        count += len(a)
        ends += int(bool(len(a)))
        changed += int(np.count_nonzero(a != b))
        flips += int(np.count_nonzero(a*b < 0))
        before += float(a @ a)
        after += float(b.astype(float) @ b)
        if enabled:
            seq.advantages = seq.advantages.copy()
            seq.advantages[use] = b
    require(seats == [games, games], 'Incomplete seat coverage')
    # Report the same counterfactual on controls. Only treatment consumes it.
    return original, dict(enabled=enabled, mass=MASS, gain=GAIN, games=games, runner_rows=rows,
                          voluntary=count, active_games=ends, changed=changed, flips=flips,
                          base_squared=before, mixed_squared=after)


def check(update, enabled):
    """Check every original or resumed marker without loading any external weights."""
    info = update.get('actor_mix', {})
    require(type(enabled) is bool and info.get('enabled') is enabled and info.get('mass') == MASS
            and info.get('gain') == GAIN and update['teacher_free'] is True
            and not {'paired_actor', 'robust_actor', 'runner_critic', 'decision_critic',
                     'uncertainty_gae'} & update.keys(), 'Wrong actor treatment')
    require(all(type(info[k]) is int for k in ('runner_rows', 'voluntary', 'active_games', 'changed',
                                               'flips', 'games'))
            and info['games'] == update['games'] and 0 < info['active_games'] <= info['games']
            and info['active_games'] <= info['voluntary'] <= min(info['runner_rows'], update['decisions'])
            and 0 <= info['flips'] <= info['changed'] <= info['voluntary'] and info['changed'] > 0
            and all(type(info[k]) is float and 0 < info[k] and math.isfinite(info[k])
                    for k in ('base_squared', 'mixed_squared')), 'Incomplete Runner evidence')
    raw, actual = update['baseline_behavior_sha256'], update['behavior_sha256']
    require(all(re.fullmatch('[0-9a-f]{64}', s) for s in (raw, actual))
            and (raw != actual) == enabled, 'Changed or missing actor digest')
    return raw
