"""Stable checkpoint prefix for repeated native job backups.

Sent with the operator's freeze command. Keep the pinned queue packer's
member selection and plain tar format. Only ordering and gzip framing
change. Each generation can still be restored without any previous one.
"""
import gzip
from hashlib import sha256
from pathlib import Path
import tarfile


def native_snapshot(spec, complete, previous, packer):
    outputs = [Path(name) for name in spec['outputs']]
    marks = packer['committed'](outputs[0], True)
    if not complete and len(marks) <= previous:
        return dict(count=len(marks))
    weights, rest = [], []
    for root in outputs:
        if root.name.endswith('-controls') and not complete:
            continue
        if complete and not root.is_dir() and not root.name.endswith('-controls'):
            raise ValueError('Missing declared output directory')
        for path in packer['members'](root, True, marks, complete):
            (weights if path.suffix == '.pt' else rest).append(path)
    # A second arm may sort before the first. Put new checkpoints at
    # the end regardless of arm names. Timestamps affect compression
    # locality only. A matching timestamp never authorizes a range copy.
    weights.sort(key=lambda p: (p.stat().st_mtime_ns, p.as_posix()))
    log = Path('reports') / (spec['name'] + '.log')
    target = Path('snapshot.tar.gz')
    with target.open('wb') as raw, gzip.GzipFile(filename='', mode='wb', fileobj=raw,
                                                  mtime=0, compresslevel=1) as compressed:
        with tarfile.open(fileobj=compressed, mode='w', dereference=True) as tar:
            for path in (*weights, log, *rest):
                tar.add(path, recursive=False)
    with target.open('rb') as src:
        digest = sha256()
        while chunk := src.read(1024**2):
            digest.update(chunk)
    return dict(count=len(marks), sha256=digest.hexdigest())
