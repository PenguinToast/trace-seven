"""E851. E542 retention with independent initial weights and offline panels.

Lane 0 starts from scratch.pt in the window. Lane 1's optimizer is in the
immutable inputs. Match every marker to its own parent before applying the
common evidence checks. Preserve the byte commitments of the original
markers, including their RNG states, throughout retirement and restart.
"""
from contextlib import contextmanager
from functools import partial
from hashlib import sha256
import json
from pathlib import Path
import re
from unittest.mock import patch

from checkpoint_window import require
import span_window as span
from span_window import MID, ROUNDS, _bind, _committed, _frontier, _limits, _receipt, retention
import window_archive as archive
from window_archive import encode


NAMES = ('circuit-a', 'circuit-b')
_scope = _bind(span._scope, NAMES=NAMES)
locked = contextmanager(_bind(span.locked.__wrapped__, NAMES=NAMES))


@contextmanager
def scope():
    """For the isolated worker only. Operator readers never mutate E542."""
    with patch.object(span, 'NAMES', NAMES), span.scope():
        yield


def _record(job, complete, rounds, mid, hashes, receipts, missing=None, *, parents):
    require(type(complete) is bool and (not complete or len(receipts) == 2*rounds),
            'Incomplete circuit terminal')
    require(not complete or {'study.json', 'lane0.log', 'lane1.log'} <= hashes.keys(),
            'Missing circuit terminal evidence')
    require(all('/' not in key or key.startswith(('lane0/', 'lane1/', 'reports/')) for key in hashes),
            'Unexpected online evaluation')
    require(len(parents) == 2 and all(re.fullmatch('[0-9a-f]{64}', p) for p in parents)
            and parents[0] != parents[1] and hashes.get('scratch.pt') == parents[0],
            'Changed or repeated circuit origin')
    # E449 expects a single common parent. Validate the second origin here,
    # project that one field for E449 and keep the untouched marker digests.
    common = receipts.copy()
    for stem, raw in receipts.items():
        if stem.startswith('lane1/'):
            row = json.loads(raw, object_pairs_hook=archive._unique)
            require(row['identity']['initial'] == parents[1], 'Wrong lane1 initial checkpoint')
            row['identity']['initial'] = parents[0]
            common[stem] = encode(row)
    record = span._record(job, False, rounds, mid, hashes, common, missing)
    record.update(terminal=complete, markers={k: sha256(v).hexdigest() for k, v in receipts.items()})
    return record


def native_snapshot(spec, complete, previous, packer, *, rounds=ROUNDS, mid=MID):
    _limits(rounds, mid)
    with locked(_scope(spec, rounds)):
        folder = Path('.neural/study')/spec['name']
        parents = tuple(archive._digest(folder/p) for p in ('parent.pt', 'lane1.pt'))
        pack = _bind(span._pack, _scope=_scope, _record=partial(_record, parents=parents))
        return pack(spec, complete, previous, packer, rounds=rounds, mid=mid)


def validate(path, job, terminal=None, *, rounds=ROUNDS, mid=MID, parents=None):
    _limits(rounds, mid)
    _scope(job, rounds)
    if parents is None:
        import circuit_plan as plan
        pair = plan.course(plan.TARGET).parents[job['name']]
        parents = tuple(pair[lane]['checkpoint'] for lane in ('lane0', 'lane1'))
    check = _bind(span._validator(), _scope=_scope, _record=partial(_record, parents=parents))
    return check(path, job, terminal=terminal, rounds=rounds, mid=mid)
