"""E786. Balance the two seats' selected-logit gradient energy once per rollout.

Use only accepted behavior probabilities and ordinary actor advantages.
These are pre-update score derivatives, not backbone gradient norms.
"""
from math import isclose, isfinite, sqrt

from shared_epoch import verify
from span_parents import PARENTS as SOURCES


SEEDS = {'balance-a': (1249, 1249), 'balance-b': (1259, 1259)}
TREATMENT = {'balance-a': 1, 'balance-b': 0}
PARENTS = {'balance-a': SOURCES['span-a'], 'balance-b': SOURCES['span-b']}
SEATS = ('corp', 'runner')


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def assignment(seed, arm, workload):
    require(type(seed) is int and arm in ('lane0', 'lane1'), 'Invalid balance assignment')
    slot = int(arm[-1])
    name, = [k for k, pair in SEEDS.items() if seed == pair[slot]]
    return dict(parent=PARENTS[name].copy(), seed=seed, workload=workload, rate=3e-6,
                entropy=.003, shared=True, balanced=TREATMENT[name] == slot)


def scales(corp, runner, enabled):
    if not enabled or not corp or not runner:
        return 1., 1.
    return tuple(min(1.5, max(.75, sqrt((corp+runner)/(2*g)))) for g in (corp, runner))


def check(receipt, enabled, games, decisions):
    """Validate an original or restored receipt without importing the learner."""
    require(type(enabled) is bool and type(games) is int and games > 0
            and type(decisions) is int and decisions >= 0
            and type(receipt) is dict and receipt.keys() == {'enabled', 'games', *SEATS}
            and receipt['enabled'] is enabled and type(receipt['games']) is int
            and receipt['games'] == games, 'Wrong balance arm or game count')
    rows = [receipt[seat] for seat in SEATS]
    for row in rows:
        require(type(row) is dict and row.keys() == {'rows', 'choices', 'changed', 'scale', 'before', 'after'}
                and all(type(row[k]) is int for k in ('rows', 'choices', 'changed'))
                and games <= row['rows'] and 0 <= row['changed'] <= row['choices'] <= row['rows']
                and all(type(row[k]) is float and isfinite(row[k]) and row[k] >= 0
                        for k in ('scale', 'before', 'after'))
                and row['before'] <= 4*row['choices'], 'Invalid seat balance evidence')
    require(sum(r['choices'] for r in rows) == decisions, 'Missing voluntary decisions')
    expected = scales(rows[0]['before'], rows[1]['before'], enabled)
    for row, scale in zip(rows, expected, strict=True):
        require(isclose(row['scale'], scale, rel_tol=1e-14)
                and isclose(row['after'], row['before']*scale**2, rel_tol=2e-7)
                and (scale != 1. or not row['changed'])
                and (row['changed'] or row['after'] == row['before']), 'Wrong actor scaling')


def _seat(seq):
    import numpy as np

    n = len(seq.rows)
    require(n and type(seq.result) is int and seq.result in (-1, 1) and seq.value_weights is None
            and seq.behavior is not None and len(seq.behavior) == n
            and all(isinstance(x, np.ndarray) and x.dtype == np.float32 and x.shape == (n,)
                    for x in (seq.advantages, seq.returns)), 'Incomplete seat trajectory')
    header = np.asarray([r[:5] for r in seq.rows])
    require(header.shape == (n, 5) and header.dtype.kind in 'iu' and header[0, 4] in (0, 1)
            and np.all(header[:, 4] == header[0, 4]) and np.all(header[:, 2] >= 0)
            and np.all(header[:, 2] < header[:, 1]) and not header[:-1, 3].any()
            and header[-1, 3] == seq.result, 'Invalid seat, choice or terminal result')
    logp, values, _ = zip(*seq.behavior, strict=True)
    forecasts = np.asarray((logp, values))
    require(forecasts.shape == (2, n) and forecasts.dtype.kind in 'fiu' and np.isfinite(forecasts).all()
            and np.all(forecasts[0] <= 0) and np.all(np.abs(forecasts[1]) <= 1),
            'Invalid behavior probability or value')
    use = header[:, 1] > 1
    # Both ordinary targets advance only at voluntary observations.
    original, targets = np.empty_like(seq.advantages), np.empty_like(seq.returns)
    actor = critic = seq.result
    for i in reversed(range(n)):
        value = values[i]
        original[i], targets[i] = actor-value, critic
        if use[i]:
            actor = value + .8*(actor-value)
            critic = value + .95*(critic-value)
    require(np.array_equal(original, seq.advantages) and np.array_equal(targets, seq.returns),
            'Expected ordinary .8/.95 credit')
    return SEATS[header[0, 4]], use, -np.expm1(forecasts[0, use].astype(float))


def adjust(sequences, enabled):
    """Replace only voluntary advantages after the entire batch passes validation."""
    import numpy as np

    require(type(enabled) is bool and isinstance(sequences, (tuple, list)) and len(sequences)
            and len(sequences) % 2 == 0 and len({id(s) for s in sequences}) == len(sequences),
            'Missing or repeated seat trajectory')
    result = dict(enabled=enabled, games=len(sequences)//2)
    for seat in SEATS:
        result[seat] = dict(rows=0, choices=0, changed=0, scale=1., before=0., after=0.)
    pending = []
    decisions = 0
    for i, seq in enumerate(sequences):
        try:
            seat, use, score = _seat(seq)
        except (AttributeError, IndexError, TypeError) as error:
            raise ValueError('Malformed seat trajectory') from error
        if i % 2:
            prev = sequences[i-1]
            require(prev.rows[0][4] != seq.rows[0][4] and prev.result == -seq.result,
                    'Missing opposite seat or contradictory outcome')
        row = result[seat]
        base = seq.advantages[use].astype(float)
        gradient = base*score
        row['rows'] += len(use)
        row['choices'] += len(base)
        row['before'] += float(gradient @ gradient)
        decisions += len(base)
        pending.append((seq, row, use, score, base))

    result['corp']['scale'], result['runner']['scale'] = scales(
        result['corp']['before'], result['runner']['before'], enabled)
    replacements = []
    for seq, row, use, score, base in pending:
        updated = (base*row['scale']).astype(np.float32)
        gradient = updated*score
        row['after'] += float(gradient @ gradient)
        row['changed'] += int(np.count_nonzero(updated != base))
        if row['scale'] != 1.:
            replacement = seq.advantages.copy()
            replacement[use] = updated
            replacements.append((seq, replacement))
    check(result, enabled, result['games'], decisions)
    for seq, replacement in replacements:
        seq.advantages = replacement
    return result
