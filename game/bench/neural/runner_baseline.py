"""E565. Compare ordinary PPO with E564's same-seat Runner control variate.

Always calculate both arms after credit, before recurrent slicing. The
baseline uses the previous voluntary forecast and the current one only.
Leave rewards, future bootstraps, critic targets and policy inputs intact.
"""
from hashlib import sha256
from math import isclose, isfinite
import re
from struct import pack

from span_parents import PARENTS as SOURCES


SEEDS = {'baseline-a': (857, 857), 'baseline-b': (859, 859)}
TREATMENT = {'baseline-a': 1, 'baseline-b': 0}
PARENTS = {'baseline-a': SOURCES['span-a'], 'baseline-b': SOURCES['span-b']}
GAIN = .25


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def assignment(seed, arm, workload):
    require(type(seed) is int and arm in ('lane0', 'lane1'), 'Invalid baseline assignment')
    slot = int(arm[-1])
    name, = [k for k, pair in SEEDS.items() if seed == pair[slot]]
    return dict(parent=PARENTS[name].copy(), seed=seed, workload=workload, rate=3e-6,
                entropy=.003, lagged=TREATMENT[name] == slot, gain=GAIN)


def verify(record, enabled, decisions):
    """Validate seat coverage, squared norms and the selected PPO digest on restore."""
    require(type(enabled) is bool and record['enabled'] is enabled and record['gain'] == GAIN
            and type(decisions) is int and decisions > 0 and len(record['seats']) == 2
            and all(isinstance(record[k], str) and re.fullmatch('[0-9a-f]{64}', record[k])
                    for k in ('base', 'weighted'))
            and record['applied'] == record['weighted' if enabled else 'base'],
            'Wrong baseline input')
    total = 0
    for side, seat in enumerate(record['seats']):
        n, active, changed, flips = (seat[k] for k in ('count', 'active_games', 'changed', 'flips'))
        a, b, d, cross = (seat[k] for k in ('base_sq', 'weighted_sq', 'delta_sq', 'base_delta'))
        require(all(type(k) is int for k in (n, active, changed, flips))
                and 0 <= active <= n and bool(active) == bool(n)
                and 0 <= flips <= changed <= n-active and (side or not changed)
                and all(type(k) in (float, int) and isfinite(k) for k in (a, b, d, cross))
                and a >= 0 and b >= 0 and 0 <= d <= changed*(2*GAIN+1e-6)**2
                and (n or a == 0) and (d > 0) == bool(changed)
                and cross*cross <= a*d*(1+1e-10)
                and isclose(b, a+2*cross+d, rel_tol=1e-10, abs_tol=1e-12)
                and (changed or a == b), 'Bad baseline credit')
        total += n
    require(total == decisions and bool(record['seats'][1]['changed']) == (record['weighted'] != record['base']),
            'Incorrect baseline coverage or digest')


def adjust(sequences, games, decisions, enabled):
    import numpy as np

    require(type(enabled) is bool and type(games) is int and games > 0 and len(sequences) == 2*games,
            'Missing baseline arm or games')
    before, after = sha256(), sha256()
    seats = [dict(count=0, active_games=0, changed=0, flips=0, base_sq=0., weighted_sq=0.,
                  delta_sq=0., base_delta=0.) for _ in range(2)]
    replacements = []
    for j, seq in enumerate(sequences):
        n, a = len(seq.rows), seq.advantages
        require(n and seq.result in (-1, 1) and len(seq.behavior) == n and seq.value_weights is None
                and seq.rows[-1][3] == seq.result
                and all(x.dtype == np.float32 and x.shape == (n,) and np.isfinite(x).all()
                        for x in (a, seq.returns)), 'Invalid ordinary credit')
        side = int(seq.rows[0][4])
        require(side in (0, 1) and all(r[4] == side and r[1] >= 1 for r in seq.rows),
                'Mixed seat or invalid menu')
        if j % 2:
            prev = sequences[j-1]
            require(prev.rows[0][4] != side and prev.result == -seq.result, 'Missing opposite seat')
        use = np.fromiter((r[1] > 1 for r in seq.rows), dtype=bool, count=n)
        old = a[use].astype(float)
        weighted = a
        seat = seats[side]
        seat['count'] += len(old)
        seat['active_games'] += int(bool(len(old)))
        sq = float(old @ old)
        seat['base_sq'] += sq
        if side and len(old):
            v = np.fromiter((r[1] for r in seq.behavior), dtype=float, count=n)[use]
            require((abs(v) <= 1).all(), 'Invalid Runner forecast')
            # E564 adds in double precision to stored FP32 advantages. Do not
            # advance on forced prompts or carry a lag into another game.
            weighted = a.copy()
            shift = GAIN*np.diff(v, prepend=v[0])
            weighted[use] = np.where(shift == 0, old, old+shift)
            new = weighted[use].astype(float)
            delta = new-old
            seat['changed'] += int(np.count_nonzero(delta))
            seat['flips'] += int(np.count_nonzero(old*new < 0))
            seat['delta_sq'] += float(delta @ delta)
            seat['base_delta'] += float(old @ delta)
            sq = float(new @ new)
            replacements.append((seq, weighted))
        seat['weighted_sq'] += sq
        header = pack('<BI', side, n) + use.tobytes()
        for digest, values in ((before, a), (after, weighted)):
            digest.update(header)
            digest.update(values.tobytes())
    result = dict(enabled=enabled, gain=GAIN, seats=seats, base=before.hexdigest(), weighted=after.hexdigest(),
                  applied=(after if enabled else before).hexdigest())
    verify(result, enabled, decisions)
    if enabled:
        for seq, weighted in replacements:
            seq.advantages = weighted
    return result
