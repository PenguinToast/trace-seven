"""E513. Compare fixed Runner actor decays on the E428 two-seat rollout.

Both arms calculate the same counterfactual. Only the enabled arm uses
it for voluntary Runner choices. The original critic and Corp stay fixed.
"""
from hashlib import sha256
import math
import re


RATE = .865
GAIN = .847
ORIGINAL = '353d235ebb84dfbb2eb60420378fa0efd2afa9142c9831e505bbee2bd3c760b2'
ENABLED = None


def require(ok, message):
    if not ok:
        raise ValueError(message)


def inject(raw):
    """Hook completed seat credit before the original and actual PPO digests."""
    require(sha256(raw).hexdigest() == ORIGINAL, 'Changed E428 credit implementation')
    anchor = '    # Preserve the original PPO input digest and separately hash the actual'
    text = raw.decode()
    require(text.count(anchor) == 1, 'Missing credit hook')
    text = text.replace(anchor, """    from runner_trace import adjust, ENABLED
    if (clock_info or standard or gru_width is not None or pump_spec is not None
            or masks or prior_returns is not None):
        raise ValueError('Expected unmodified two-seat credit')
    standard, clock_info['runner_trace'] = adjust(sequences, games, ENABLED)

""" + anchor)
    compile(text, 'native.py', 'exec')
    return text.encode()


def adjust(sequences, games, enabled):
    """Check ordinary .8/.95 credit on every row before changing any array."""
    import numpy as np

    require(type(enabled) is bool and type(games) is int and games > 0 and len(sequences) == 2*games,
            'Missing arm or incomplete games')
    original, replacements = [], []
    count = rows = active = changed = flips = 0
    before = after = 0.
    for j, seq in enumerate(sequences):
        n = len(seq.rows)
        require(n and seq.result in (-1, 1) and len(seq.behavior) == n and seq.value_weights is None
                and seq.rows[-1][3] == seq.result
                and all(isinstance(a, np.ndarray) and a.dtype == np.float32 and a.shape == (n,)
                        and np.isfinite(a).all() for a in (seq.advantages, seq.returns)),
                'Invalid base trajectory')
        side = int(seq.rows[0][4])
        require(side in (0, 1) and all(r[4] == side and r[1] >= 1 for r in seq.rows),
                'Mixed seat history or invalid menu')
        if j % 2:
            previous = sequences[j-1]
            require(previous.rows[0][4] != side and previous.result == -seq.result, 'Incomplete seat coverage')
        original.append(seq.advantages)
        use = np.fromiter((r[1] > 1 for r in seq.rows), dtype=bool, count=n)
        base, targets = np.empty_like(seq.advantages), np.empty_like(seq.returns)
        trace = seq.advantages.copy() if side else None
        actor = critic = following = seq.result
        carry = 0.
        for i in reversed(range(n)):
            old = seq.behavior[i][1]
            require(-1 <= old <= 1, 'Invalid old forecast')
            base[i], targets[i] = actor - old, critic
            if use[i]:
                actor = old + .8 * (actor - old)
                critic = old + .95 * (critic - old)
                if side:
                    # As in response_clock.actor, accumulate in double precision.
                    # Forced prompts contribute neither a TD change nor a tick.
                    carry = following - old + RATE * carry
                    following = old
                    trace[i] = GAIN * carry
        require(np.array_equal(base, seq.advantages) and np.array_equal(targets, seq.returns),
                'Expected ordinary .8 actor and .95 critic credit')
        if not side:
            continue
        a, b = seq.advantages[use].astype(float), trace[use].astype(float)
        rows += n
        count += len(a)
        active += int(bool(len(a)))
        changed += int(np.count_nonzero(a != b))
        flips += int(np.count_nonzero(a*b < 0))
        before += float(a @ a)
        after += float(b @ b)
        replacements.append((seq, trace))
    require(len(replacements) == games and changed > 0 and before > 0 and after > 0,
            'Missing Runner trace signal')
    if enabled:
        for seq, trace in replacements:
            seq.advantages = trace
    return original, dict(enabled=enabled, rate=RATE, gain=GAIN, games=games, runner_rows=rows,
                          voluntary=count, active_games=active, changed=changed, flips=flips,
                          base_squared=before, trace_squared=after)


def check(update, enabled):
    """Reject a changed arm, incomplete counterfactual or missing digest on resume."""
    info = update.get('runner_trace')
    counts = ('runner_rows', 'voluntary', 'active_games', 'changed', 'flips', 'games')
    energy = ('base_squared', 'trace_squared')
    require(type(enabled) is bool and type(info) is dict
            and info.keys() == {'enabled', 'rate', 'gain', *counts, *energy}
            and info['enabled'] is enabled and info['rate'] == RATE and info['gain'] == GAIN
            and update.get('teacher_free') is True
            and not {'paired_actor', 'robust_actor', 'runner_critic', 'decision_critic',
                     'uncertainty_gae', 'actor_mix'} & update.keys(), 'Wrong actor treatment')
    require(all(type(info[k]) is int for k in counts) and type(update.get('games')) is int
            and type(update.get('decisions')) is int and info['games'] == update['games']
            and 0 < info['active_games'] <= info['games'] <= info['runner_rows']
            and info['active_games'] <= info['voluntary'] <= min(info['runner_rows'], update['decisions'])
            and 0 <= info['flips'] <= info['changed'] <= info['voluntary'] and info['changed'] > 0
            and all(type(info[k]) is float and 0 < info[k] and math.isfinite(info[k]) for k in energy),
            'Incomplete Runner evidence')
    raw, actual = update.get('baseline_behavior_sha256'), update.get('behavior_sha256')
    require(all(isinstance(s, str) and re.fullmatch('[0-9a-f]{64}', s) for s in (raw, actual))
            and (raw != actual) == enabled, 'Changed or missing actor digest')
    return raw
