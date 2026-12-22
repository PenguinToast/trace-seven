"""E1343. Isolate Traverse's recovery windows and authenticate both Summit origins."""
from contextlib import contextmanager

import circuit_window as circuit
import span_window as span
from span_window import MID, ROUNDS, _bind, _committed, _frontier, _limits, _receipt, retention
from window_archive import encode


NAMES = ('traverse-a', 'traverse-b')
_scope = _bind(span._scope, NAMES=NAMES)
locked = contextmanager(_bind(span.locked.__wrapped__, NAMES=NAMES))
native_snapshot = _bind(circuit.native_snapshot, _scope=_scope, locked=locked)
_validate = _bind(circuit.validate, _scope=_scope)


def validate(path, job, terminal=None, *, rounds=ROUNDS, mid=MID, parents=None):
    _limits(rounds, mid)
    _scope(job, rounds)
    if parents is None:
        import traverse_plan as plan
        pair = plan.course(plan.TARGET).parents[job['name']]
        parents = tuple(pair[lane]['checkpoint'] for lane in ('lane0', 'lane1'))
    return _validate(path, job, terminal, rounds=rounds, mid=mid, parents=parents)
