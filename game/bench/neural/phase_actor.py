"""E556. Apply E555's fixed main-phase weights to voluntary actor advantages.

Always compute the counterfactual on the same audited sequences. Neither
the critic nor any policy inputs, probability targets or rewards change.
"""
from hashlib import sha256
from math import isclose, isfinite
import re
from struct import pack

from span_parents import PARENTS as SOURCES

SEEDS = {'phase-a': (839, 839), 'phase-b': (853, 853)}
TREATMENT = {'phase-a': 1, 'phase-b': 0}
PARENTS = {'phase-a': SOURCES['span-a'], 'phase-b': SOURCES['span-b']}
# sqrt(1 + 3 * main selected-logit energy / total) on the earlier
# E510/E516 games only. No division by the current batch mean.
DENOMINATORS = (1.59524037263649, 1.61827515046530)


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def assignment(seed, arm, workload):
    require(type(seed) is int and arm in ('lane0', 'lane1'), 'Invalid phase assignment')
    slot = int(arm[-1])
    name, = [k for k, pair in SEEDS.items() if seed == pair[slot]]
    return dict(parent=PARENTS[name].copy(), seed=seed, workload=workload, rate=3e-6,
                entropy=.003, phase_weight=TREATMENT[name] == slot, denominators=list(DENOMINATORS))


def verify(record, enabled, decisions):
    """Check the magnitudes, coverage and digest selected for the actual PPO input."""
    require(type(enabled) is bool and record['enabled'] is enabled and type(decisions) is int
            and decisions > 0 and len(record['seats']) == 2
            and all(re.fullmatch('[0-9a-f]{64}', record[k]) for k in ('base', 'weighted'))
            and record['base'] != record['weighted']
            and record['applied'] == record['weighted' if enabled else 'base'],
            'Wrong phase input')
    count = 0
    for seat, d in zip(record['seats'], DENOMINATORS, strict=True):
        main, other = seat['main'], seat['other']
        a, b, c = seat['main_sq'], seat['other_sq'], seat['weighted_sq']
        require(all(type(n) is int and n >= 0 for n in (main, other))
                and all(isfinite(v) and v >= 0 for v in (a, b, c))
                and (main or a == 0) and (other or b == 0)
                and isclose(c, (4*a+b)/(d*d), rel_tol=3e-7), 'Bad phase weights')
        count += main + other
    require(count == decisions, 'Missing voluntary actor terms')


def adjust(sequences, games, decisions, enabled):
    import numpy as np

    require(type(enabled) is bool and type(games) is int and games > 0 and len(sequences) == 2*games,
            'Missing phase arm or games')
    before, after = sha256(), sha256()
    seats = [dict(main=0, other=0, main_sq=0., other_sq=0., weighted_sq=0.) for _ in range(2)]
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
        # Compact header[7] is the typed, visible phase. Ignore display labels.
        modes = np.fromiter((0 if r[1] == 1 else 2 if r[7] == 2 else 1 for r in seq.rows),
                            dtype=np.uint8, count=n)
        main, other = modes == 2, modes == 1
        weighted = a.copy()
        weighted[main] *= 2/DENOMINATORS[side]
        weighted[other] *= 1/DENOMINATORS[side]
        seat = seats[side]
        seat['main'] += int(main.sum())
        seat['other'] += int(other.sum())
        sq = np.square(a, dtype=np.float64)
        seat['main_sq'] += float(sq[main].sum())
        seat['other_sq'] += float(sq[other].sum())
        seat['weighted_sq'] += float(np.square(weighted[modes != 0], dtype=np.float64).sum())
        header = pack('<BI', side, n) + modes.tobytes()
        for digest, values in ((before, a), (after, weighted)):
            digest.update(header)
            digest.update(values.tobytes())
        replacements.append(weighted)
    result = dict(enabled=enabled, seats=seats, base=before.hexdigest(), weighted=after.hexdigest(),
                  applied=(after if enabled else before).hexdigest())
    verify(result, enabled, decisions)
    if enabled:
        for seq, weighted in zip(sequences, replacements, strict=True):
            seq.advantages = weighted
    return result
