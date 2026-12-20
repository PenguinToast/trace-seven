"""E721. Allocate one dense and one shared PPO learner per late Scratch parent."""
from shared_epoch import verify
from span_parents import PARENTS as SOURCES


SEEDS = {'shared-a': (1091, 1091), 'shared-b': (1093, 1093)}
TREATMENT = {'shared-a': 1, 'shared-b': 0}
PARENTS = {'shared-a': SOURCES['span-a'], 'shared-b': SOURCES['span-b']}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def assignment(seed, arm, workload):
    require(type(seed) is int and arm in ('lane0', 'lane1'), 'Invalid shared assignment')
    slot = int(arm[-1])
    name, = [k for k, pair in SEEDS.items() if seed == pair[slot]]
    return dict(parent=PARENTS[name].copy(), seed=seed, workload=workload, rate=3e-6,
                entropy=.003, shared=TREATMENT[name] == slot)
