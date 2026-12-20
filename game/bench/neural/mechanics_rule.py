"""Matched late Scratch continuation with and without mechanics supervision."""
from shared_epoch import verify
from span_parents import PARENTS as SOURCES


SEEDS = {'mechanics-a': (1217, 1217), 'mechanics-b': (1223, 1223)}
TREATMENT = {'mechanics-a': 1, 'mechanics-b': 0}
PARENTS = {'mechanics-a': SOURCES['span-a'], 'mechanics-b': SOURCES['span-b']}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def assignment(seed, arm, workload):
    require(type(seed) is int and arm in ('lane0', 'lane1'), 'Invalid mechanics assignment')
    slot = int(arm[-1])
    name, = [k for k, pair in SEEDS.items() if seed == pair[slot]]
    return dict(parent=PARENTS[name].copy(), seed=seed, workload=workload, rate=3e-6,
                entropy=.003, shared=True, mechanics=0. if TREATMENT[name] == slot else .2)
