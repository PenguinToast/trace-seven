"""E542. Long duplex snapshots and proof after verified online retirement.

Only the operator publishes retired.span, under locked(), from a previously
verified nonterminal window. It is local bookkeeping, never recovery input.
The next snapshot reconstructs the entire v2 receipt from committed files.
"""
from contextlib import contextmanager
from functools import cache, lru_cache
from hashlib import sha256
import inspect
import json
import os
from pathlib import Path
from types import FunctionType, SimpleNamespace
from unittest.mock import patch

import checkpoint_window as window
from checkpoint_window import require
import window_archive as archive
from window_archive import encode


ROUNDS, MID = 240, 120
NAMES = ('span-a', 'span-b')


def _limits(rounds, mid):
    require(type(rounds) is type(mid) is int and (rounds, mid) in ((ROUNDS, MID), (4, 1)),
            'Unexpected span length or midpoint')


def _scope(job, rounds):
    require(job['name'] in NAMES and job['args'][3:4] == [str(ROUNDS)], 'Expected a span job')
    # The CPU pilot keeps the full command and runs four short updates.
    return archive._scope(job, ROUNDS)


def retention(count, *, rounds=ROUNDS, mid=MID):
    _limits(rounds, mid)
    require(type(count) is int and 1 <= count <= 2*rounds, 'Invalid span progress')
    return {'scratch.pt'} | {
        f'lane{slot}/{update-1:04d}.pt'
        for slot, tip in enumerate(((count+1)//2, count//2))
        for update in (mid, tip) if 0 < update <= tip
    }


@contextmanager
def locked(root):
    """Serialize freezes, retirement and proof of an individual update.

    Lock outside the root. A first poll may race the creation of queue.json
    and setup uses the empty directory to recognize a new experiment.
    """
    root = Path(root)
    require(root.name in NAMES and root.resolve() == root.absolute() == Path.cwd()/'.neural'/root.name,
            'Unexpected span workspace')
    path = root.with_name('.'+root.name+'.lock')
    require(not path.is_symlink(), 'Unsafe span lock')
    with path.open('a+b') as f:
        if os.name == 'nt':
            import msvcrt
            f.seek(0)
            msvcrt.locking(f.fileno(), msvcrt.LK_LOCK, 1)
        else:
            import fcntl
            fcntl.flock(f.fileno(), fcntl.LOCK_EX)
        yield  # Closing the dedicated file releases its lock on both platforms.


def _bind(fn, **overrides):
    """Use the pinned checks without changing other plans on the operator."""
    require(overrides.keys() <= set(fn.__code__.co_names), 'Changed window interface')
    bound = FunctionType(fn.__code__, dict(fn.__globals__, **overrides), fn.__name__, fn.__defaults__)
    bound.__kwdefaults__ = fn.__kwdefaults__
    return bound


_committed = _bind(window.committed, retention=retention)
_record = _bind(archive._record, window=SimpleNamespace(retention=retention))


def _receipt(root, name):
    path = root/name
    if not os.path.lexists(path):
        return None
    require(window.regular(path).stat().st_size <= 1 << 20, 'Oversized span manifest')
    return path.read_bytes()


def _frontier(root, job_sha256, count, rounds, mid, restored, retired):
    """Rebuild each authorization from the same job's original raw markers."""
    latest = None
    for raw in (restored, retired):
        if raw is None:
            continue
        doc = json.loads(raw)
        n = doc.get('count') if isinstance(doc, dict) else None
        require(type(n) is int and (latest is None or n >= latest['count']) and n <= count,
                'Regressed or uncommitted span prefix')
        prefix = _committed(root, n, rounds=rounds, mid=mid)
        require(raw == encode(dict(prefix, version=2, terminal=False, job_sha256=job_sha256)),
                'Changed span commitments')
        latest = prefix
    return latest


def _missing(root, job, count, rounds, mid):
    latest = _frontier(root, sha256(encode(job)).hexdigest(), count, rounds, mid,
                       _receipt(root, 'window.json'), _receipt(root, 'retired.span'))
    # An interrupted prune may have removed only part of the authorized
    # set. The ordinary packer still checks every surviving weight's bytes.
    return {} if latest is None else {path: digest for path, digest in latest['omitted'].items()
                                      if not os.path.lexists(root/path)}


_pack = _bind(archive.native_snapshot, _scope=_scope, _restored=_missing, _record=_record)


def native_snapshot(spec, complete, previous, packer, *, rounds=ROUNDS, mid=MID):
    _limits(rounds, mid)
    with locked(_scope(spec, rounds)):
        return _pack(spec, complete, previous, packer, rounds=rounds, mid=mid)


@cache
def _validator():
    """Increase just the E449 transport bounds that constrain this study."""
    source = inspect.getsource(archive.validate)
    for old, new in (
        ('len(seen) < 2048', 'len(seen) < 8192'),
        ('member.size <= 64 << 20',
         "member.size <= ((160 if name in (root+'/lane0-workload.json', root+'/lane1-workload.json') else 64) << 20)"),
        ('stream.tell()+member.size <= 3072 << 20', 'stream.tell()+member.size <= 8 << 30'),
        ('len(receipts) <= 80', 'len(receipts) <= 2*rounds'),
    ):
        require(source.count(old) == 1, 'Changed sparse archive limits')
        source = source.replace(old, new)
    namespace = dict(vars(archive), _scope=_scope, _record=_record)
    exec(compile(source, archive.__file__, 'exec'), namespace)
    return namespace['validate']


def validate(path, job, terminal=None, *, rounds=ROUNDS, mid=MID):
    _limits(rounds, mid)
    return _validator()(path, job, terminal=terminal, rounds=rounds, mid=mid)


def _reviewer(root, pin, *, rounds, mid, job_sha256):
    """After training an original restart tip may itself have been retired."""
    import panel_pair_proof as proof

    _limits(rounds, mid)
    @lru_cache(maxsize=1)
    def authorize(restored, retired):
        require((None if restored is None else sha256(restored).hexdigest()) == pin,
                'Changed original span restore')
        return _frontier(root, job_sha256, rounds*2, rounds, mid, restored, retired)

    def review(folder, i, spec, marker):
        require(folder.parent == root and folder.name in ('lane0', 'lane1') and type(i) is int
                and 0 <= i < rounds, 'Wrong span proof lane')
        stem = f'{folder.name}/{i:04d}'
        with locked(root):
            latest = authorize(_receipt(root, 'window.json'), _receipt(root, 'retired.span'))
            weight = stem+'.pt'
            if os.path.lexists(root/weight):
                window.regular(root/weight)
                return proof._round(folder, i, spec, marker)
            raw = window.regular(root/(stem+'.ready.json')).read_bytes()
            files = marker['files'].copy()
            require(latest is not None and latest['markers'].get(stem) == sha256(raw).hexdigest()
                    and json.loads(raw) == marker and weight in latest['omitted']
                    and files.pop('.pt') == latest['omitted'][weight], 'Unauthorized span omission')
            with patch.object(proof, 'artifacts', window.evidence):
                return proof._round(folder, i, spec, dict(marker, files=files))
    return review


@contextmanager
def scope():
    """Opt in only inside the isolated span worker and its two children."""
    import queue_curve

    @cache
    def fresh(root, job_sha256):
        return _reviewer(root, None, rounds=ROUNDS, mid=MID, job_sha256=job_sha256)

    def review(folder, *args):
        return fresh(folder.parent, os.environ['TRACE7_WINDOW_JOB_SHA256'])(folder, *args)

    with (patch.multiple(window, retention=retention, reviewer=_reviewer),
          patch.object(queue_curve, '_round', review)):
        yield
