"""E815. Compare an initially neutral action-context term against ordinary shared PPO."""
from shared_epoch import verify
from span_parents import PARENTS as SOURCES


SEEDS = {'interaction-a': (1283, 1283), 'interaction-b': (1289, 1289)}
TREATMENT = {'interaction-a': 1, 'interaction-b': 0}
PARENTS = {'interaction-a': SOURCES['span-a'], 'interaction-b': SOURCES['span-b']}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def assignment(seed, arm, workload):
    require(type(seed) is int and arm in ('lane0', 'lane1'), 'Invalid interaction assignment')
    slot = int(arm[-1])
    name, = [k for k, pair in SEEDS.items() if seed == pair[slot]]
    return dict(parent=PARENTS[name].copy(), seed=seed, workload=workload, rate=3e-6,
                entropy=.003, shared=True, diagonal=TREATMENT[name] == slot)
