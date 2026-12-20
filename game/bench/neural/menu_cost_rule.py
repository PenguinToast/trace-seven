"""E803. Zero-sum continuation credit for voluntary menu choices.

The player receives no new features. Use accepted behavior log probabilities
only after audit and recovery. The direct PPO entropy bonus remains separate.
"""
from math import isclose, isfinite, sqrt

from shared_epoch import verify
from span_parents import PARENTS as SOURCES


SEEDS = {'cost-a': (1277, 1277), 'cost-b': (1279, 1279)}
TREATMENT = {'cost-a': 1, 'cost-b': 0}
PARENTS = {'cost-a': SOURCES['span-a'], 'cost-b': SOURCES['span-b']}
SEATS = ('corp', 'runner')
STRENGTH = .0003


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def assignment(seed, arm, workload):
    require(type(seed) is int and arm in ('lane0', 'lane1'), 'Invalid cost assignment')
    slot = int(arm[-1])
    name, = [k for k, pair in SEEDS.items() if seed == pair[slot]]
    return dict(parent=PARENTS[name].copy(), seed=seed, workload=workload, rate=3e-6,
                entropy=.003, shared=True, regularized=TREATMENT[name] == slot)


def check(receipt, enabled, games, decisions):
    """Validate a marker on the trusted operator without any learner imports."""
    require(type(enabled) is bool and type(games) is int and games > 0
            and type(decisions) is int and decisions >= 0 and type(receipt) is dict
            and receipt.keys() == {'enabled', 'games', 'strength', 'net_p95', *SEATS}
            and receipt['enabled'] is enabled and type(receipt['games']) is int
            and receipt['games'] == games and receipt['strength'] == STRENGTH
            and type(receipt['net_p95']) is float and isfinite(receipt['net_p95'])
            and receipt['net_p95'] >= 0, 'Invalid cost experiment')
    counts = ('rows', 'choices', 'changed', 'returns_changed')
    measures = ('base2', 'change2', 'ratio', 'cost', 'net')
    rows = [receipt[seat] for seat in SEATS]
    for r in rows:
        require(type(r) is dict and r.keys() == {*counts, *measures}
                and all(type(r[k]) is int for k in counts)
                and all(type(r[k]) is float and isfinite(r[k]) for k in measures)
                and games <= r['rows'] and 0 <= r['returns_changed'] <= r['rows']
                and 0 <= r['changed'] <= r['choices'] <= r['rows']
                and 0 <= r['base2'] <= 4*r['choices'] and r['change2'] >= 0
                and bool(r['changed']) == bool(r['change2'])
                and (enabled or not (r['changed'] or r['returns_changed']))
                and (r['choices'] or r['cost'] == 0.)
                and isclose(r['ratio'], sqrt(r['change2']/r['base2']) if r['base2'] else 0.,
                            rel_tol=1e-14), 'Invalid seat cost evidence')
    require(sum(r['choices'] for r in rows) == decisions
            and rows[0]['net'] == -rows[1]['net'] == rows[1]['cost']-rows[0]['cost']
            and (decisions or not receipt['net_p95']), 'Unbalanced or incomplete cost evidence')


def _costs(seq):
    import numpy as np

    n = len(seq.rows)
    require(n and type(seq.result) is int and seq.result in (-1, 1) and seq.value_weights is None
            and all(isinstance(x, np.ndarray) and x.dtype == np.float32 and x.shape == (n,)
                    for x in (seq.advantages, seq.returns)), 'Expected ordinary seat credit')
    header = np.asarray([r[:5] for r in seq.rows])
    require(header.shape == (n, 5) and not header[:-1, 3].any() and header[-1, 3] == seq.result,
            'Invalid terminal result')
    logp, values, _ = zip(*seq.behavior, strict=True)
    forecasts = np.asarray((logp, values))
    use = header[:, 1] > 1
    require(forecasts.shape == (2, n) and forecasts.dtype.kind in 'fiu' and np.isfinite(forecasts).all()
            and (forecasts[0] <= 0).all() and (forecasts[0, ~use] == 0).all()
            and (np.abs(forecasts[1]) <= 1).all(), 'Invalid behavior forecasts')
    return use, np.log(header[:, 1].astype(float)) + forecasts[0], values


def _targets(seq, prior, own, other):
    """Count all intervening replies, advancing lambda only on own voluntary rows."""
    import numpy as np

    use, costs, values = own
    # prior[i] is the number of opposing rows before i. Opposing rows
    # after our last observation still contribute through the end of play.
    prefix = np.r_[0., other.cumsum()]
    replies = np.diff(prefix[np.r_[prior, len(other)]])
    original = np.empty_like(seq.advantages)
    targets = np.empty_like(seq.returns)
    actor, critic = np.zeros((2, len(use)))
    a = v = seq.result
    future = value = 0.
    for i in reversed(range(len(use))):
        old = values[i]
        original[i], targets[i] = a-old, v
        future += replies[i]
        value += replies[i] - costs[i]
        critic[i] = value
        if use[i]:
            # Exclude our own current cost from this actor term. The
            # preceding decision still sees it with the usual .8 carry.
            actor[i] = future
            future = .8*(future - costs[i])
            value *= .95
            a, v = old + .8*(a-old), old + .95*(v-old)
    require(np.array_equal(original, seq.advantages) and np.array_equal(targets, seq.returns),
            'Expected ordinary .8/.95 credit')
    advantage = original.copy()
    advantage[use] = original[use] + STRENGTH*actor[use]
    returns = (targets + STRENGTH*critic).astype(np.float32)
    require(np.isfinite(advantage).all() and np.isfinite(returns).all(), 'Nonfinite cost correction')
    return advantage, returns


def adjust(sequences, trajectories, sim, enabled):
    """Bind the seat order to accepted actions and observation hashes before applying."""
    import numpy as np
    from paired_actor import _verify

    games = len(sim.trace)
    require(type(enabled) is bool and games and len(sim.digests) == games
            and len(sequences) == len(trajectories) == 2*games
            and len({id(s) for s in sequences}) == len(sequences), 'Incomplete cost inputs')
    receipt = dict(games=games, enabled=enabled, strength=STRENGTH)
    for name in SEATS:
        receipt[name] = dict(rows=0, choices=0, changed=0, returns_changed=0,
                             base2=0., change2=0., cost=0.)
    pending, net = [], []
    decisions = 0
    for j, (trace, digest) in enumerate(zip(sim.trace, sim.digests, strict=True)):
        pair = sequences[2*j:2*j+2]
        tapes = trajectories[2*j:2*j+2]
        try:
            _verify(pair, tapes, trace, digest)
            costs = [_costs(s) for s in pair]
        except (AttributeError, IndexError, TypeError, OverflowError) as error:
            raise ValueError('Malformed paired history') from error
        sums = [float(c.sum()) for _, c, _ in costs]
        net.append(abs(sums[1]-sums[0]))
        for side, seq in enumerate(pair):
            r = receipt[SEATS[side]]
            use = costs[side][0]
            a, v = _targets(seq, tapes[side].prior_counts, costs[side], costs[1-side][1])
            base = seq.advantages[use].astype(float)
            diff = a[use]-base
            r['choices'] += len(base)
            r['rows'] += len(use)
            r['cost'] += sums[side]
            r['base2'] += float(base @ base)
            decisions += len(base)
            if enabled:
                r['change2'] += float(diff @ diff)
                r['changed'] += int(np.count_nonzero(diff))
                r['returns_changed'] += int(np.count_nonzero(v != seq.returns))
                pending.append((seq, a, v))
    receipt['net_p95'] = float(np.quantile(net, .95))
    for side, name in enumerate(SEATS):
        r = receipt[name]
        r['net'] = receipt[SEATS[1-side]]['cost'] - r['cost']
        r['ratio'] = sqrt(r['change2']/r['base2']) if r['base2'] else 0.
    check(receipt, enabled, games, decisions)
    for seq, a, v in pending:
        seq.advantages, seq.returns = a, v
    return receipt
