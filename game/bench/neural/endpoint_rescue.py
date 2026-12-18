"""Partial, standalone rescue of finished Rate C / Links evidence.

Run pack from the worker's frozen job directory. Transfer the result and
verify on the operator against the digest obtained on the authenticated
channel. No model loading, archive extraction, queue publication or resume.
The 30 intermediate optimizer checkpoints per job are deliberately omitted.
"""
import argparse
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import tarfile
import tempfile


_LINKS = '7e16ada720faacaa609db7da0088c44e6bc05e50bc82d5dbdaa9e7a019d06792'
_PLANS = {'links-a': _LINKS, 'links-b': _LINKS,
          'rate-c': '16299ccbe3c7574791e2479a82f4c24d8d9c1f442ec4a22acb2aec5c8d88bfce'}
_MAX = 192 << 20
_MARK = 'RESCUE.json'
_ZERO = bytes(512)


def _require(condition, context):
    if not condition:
        raise ValueError('Invalid endpoint rescue: ' + context)


def _layout(job):
    _require(job in _PLANS, 'job')
    if job == 'rate-c':
        return ('control', 'higher'), {'scratch': 'direct'}
    return ('access', 'current'), {'access': 'access-before', 'current': 'current-before'}


def _plan(raw, job):
    _require(sha256(raw).hexdigest() == _PLANS[job], 'jobs.json digest')
    spec, = [j for j in json.loads(raw)['jobs'] if j['name'] == job]
    _require(spec['outputs'] == [f'.neural/{job}', f'.neural/{job}-controls']
             and spec['args'][0].endswith('/native_trial.py') and spec['args'][1] == spec['outputs'][0]
             and spec['args'][spec['args'].index('--iterations') + 1] == '16', 'scope')
    return spec


def _manifest(job, data):
    """Check the same evidence on both sides. Never take a disk path from a marker."""
    try:
        return _checked(job, data)
    except (KeyError, IndexError, TypeError) as exc:
        raise ValueError('Incomplete rescue evidence') from exc


def _checked(job, data):
    arms, transfers = _layout(job)
    spec = _plan(data['jobs.json'], job)
    root, cache = spec['outputs']
    hashes = {name: sha256(raw).hexdigest() for name, raw in data.items()}
    docs = {name.removeprefix(root + '/'): h for name, h in hashes.items() if name.startswith(root + '/')}
    exit_file, log = f'reports/{job}.exit', f'reports/{job}.log'
    _require(data[exit_file].strip() == b'0' and data[log], 'unfinished worker')
    controls = {name for name in data if re.fullmatch(re.escape(cache) + '/dev/[a-f0-9]{64}.json', name)}
    _require(len(controls) == 4 and len(data) == len(docs) + len(controls) + 3, 'output scope')

    def read(name):
        return json.loads(data[root + '/' + name])

    queue, exp, study = map(read, ('queue.json', 'experiment.json', 'study.json'))
    initial = {arm: docs[arm + '.pt'] for arm in transfers}
    _require(queue['args'] == spec['args'][1:] and study['lane'] == 'scratch'
             and exp['transferred'] == initial and queue['parent'] == exp['frozen']['scratch']
             and docs['workload.json'] == exp['workload'] == study['workload']
             and set(study['performance']) == set(arms), 'experiment')
    checkpoints = {'full': queue['parent'], **{label: initial[a] for a, label in transfers.items()}}
    required = {'queue.json', 'experiment.json', 'study.json', 'workload.json'}
    required.update(a + '.pt' for a in transfers)
    for a in arms:
        required.update((a + '.log', a + '/args.json', a + '/0015.pt'))
        checkpoints[a if job == 'rate-c' else a + '-after'] = docs[a + '/0015.pt']
        for i in range(16):
            base = f'{a}/{i:04d}'
            marker = base + '.ready.json'
            required.add(marker)
            row = read(marker)
            identity = row['identity']
            _require(identity['initial'] == initial.get(a, initial.get('scratch'))
                     and identity['workload'] == docs['workload.json']
                     and identity['worker'] == queue['worker']
                     and identity['experiment'] == docs['experiment.json']
                     and identity['args'][1] == root + '/' + a, marker + ' identity')
            declared = row['files']
            expected = {'args.json': docs[a + '/args.json'], '.pt': declared['.pt']}
            _require(re.fullmatch('[a-f0-9]{64}', declared['.pt'])
                     and (i != 15 or declared['.pt'] == docs[base + '.pt']), marker + ' checkpoint')
            for tag in ('', '.choices', '.audit', '.provisional', '.disputed', '.disputes',
                        '.retry', '.referee', '.combined'):
                key = base + tag + '.json'
                if tag in ('', '.choices', '.audit') or key in docs:
                    required.add(key)
                    suffix = key.split('/')[1] if tag in ('.retry', '.referee', '.combined') else tag + '.json'
                    expected[suffix] = docs[key]
            _require(declared == expected, marker + ' file digest')
    _require(study['checkpoints'] == checkpoints and len(set(checkpoints.values())) == len(checkpoints),
             'study checkpoints')
    for label, digest in checkpoints.items():
        panel = label + '-after' if label in arms else label
        _require(read(panel + '/plan.json')['checkpoint'] == digest
                 and read(panel + '/report.json')['settings']['checkpoint'] == digest, panel + ' checkpoint')
        required.update((panel + '/plan.json', panel + '/report.json'))
        required.update(f'{panel}/{r}.{s}' for r in ('hard', 'medium', 'guarded', 'past')
                        for s in ('jsonl', 'log'))
    _require(set(docs) == required, 'missing or unexpected trial output')
    return dict(kind='partial-endpoints-v1', job=job, partial=True, omitted_intermediate_pt=30,
                checksums=hashes, checkpoints={p: h for p, h in docs.items() if p.endswith('.pt')})


def _regular(path):
    _require(path.is_file() and path.resolve(strict=True) == path.absolute(), 'regular file required')


def _limit(name):
    return (64 if name.endswith('.pt') else 12) << 20


def _collect(job):
    arms, transfers = _layout(job)
    data = {}
    total = 0

    def add(path):
        nonlocal total
        _regular(path)
        name = path.as_posix()
        size = path.stat().st_size
        total += size
        _require(len(data) < 512 and 0 <= size <= _limit(name) and total <= _MAX, 'output size')
        data[name] = path.read_bytes()
        _require(len(data[name]) == size, 'changing output')

    add(Path('jobs.json'))
    spec = _plan(data['jobs.json'], job)
    add(Path(f'reports/{job}.exit'))
    _require(data[f'reports/{job}.exit'].strip() == b'0', 'unfinished worker')
    add(Path(f'reports/{job}.log'))
    keep = {a + '.pt' for a in transfers} | {a + '/0015.pt' for a in arms}
    for output in spec['outputs']:
        root = Path(output)
        _require(root.is_dir() and root.resolve(strict=True) == root.absolute(), 'output root')
        for p in root.rglob('*'):
            _require(not p.is_symlink(), 'symlink')
            if p.suffix in ('.json', '.jsonl', '.log') or (
                    output == spec['outputs'][0] and p.relative_to(root).as_posix() in keep):
                add(p)
    return data


def _header(name, size):
    entry = tarfile.TarInfo(name)
    entry.size = size
    return entry.tobuf(format=tarfile.USTAR_FORMAT)


def _stamp(stream):
    stream.seek(0)
    h = sha256()
    while chunk := stream.read(1 << 20):
        h.update(chunk)
    return h.hexdigest()


def pack(job):
    """Create an immutable, deterministic snapshot in the worker directory."""
    data = _collect(job)
    manifest = _manifest(job, data)
    data[_MARK] = json.dumps(manifest, sort_keys=True, separators=(',', ':')).encode()
    target = Path(f'snapshot-rescue-{job}.tar.gz')
    stage = tempfile.NamedTemporaryFile(dir='.', delete=False)
    try:
        with stage:
            with gzip.GzipFile(filename='', fileobj=stage, mode='wb', compresslevel=1, mtime=0) as out:
                for name, body in sorted(data.items()):
                    out.write(_header(name, len(body)))
                    out.write(body)
                    out.write(bytes(-len(body) % 512))
                out.write(_ZERO * 2)
            stage.flush()
            os.fsync(stage.fileno())
            digest = _stamp(stage)
        del data
        if not target.exists():
            if os.name == 'nt':
                os.rename(stage.name, target)
            else:
                os.link(stage.name, target)
        return verify(target, job, digest)
    finally:
        Path(stage.name).unlink(missing_ok=True)


def verify(path, job, sha256):
    """Read-only verification against the worker digest. Never extract or unpickle."""
    _layout(job)
    path = Path(path)
    _regular(path)
    size = path.stat().st_size
    _require(0 < size <= _MAX + (1 << 20), 'archive size')
    data = {}
    with path.open('rb') as f:
        _require(_stamp(f) == sha256, 'archive SHA-256')
        f.seek(0)
        with gzip.GzipFile(fileobj=f, mode='rb') as src:
            previous = ''
            while (block := src.read(512)) != _ZERO:
                _require(len(block) == 512 and len(data) < 513, 'tar header')
                entry = tarfile.TarInfo.frombuf(block, 'utf-8', 'strict')
                name, n = entry.name, entry.size
                _require(name > previous and 0 <= n <= _limit(name) and src.tell() + n <= _MAX + (1 << 20)
                         and block == _header(name, n), 'canonical tar member')
                previous = name
                data[name] = src.read(n)
                _require(len(data[name]) == n and src.read(-n % 512) == bytes(-n % 512), 'tar member bytes')
            _require(src.read(513) == _ZERO, 'tar trailer')
    _require(_MARK in data, 'missing manifest')
    record = json.loads(data.pop(_MARK))
    manifest = _manifest(job, data)
    _require(record == manifest, 'manifest')
    return dict(job=job, name=f'snapshot-rescue-{job}.tar.gz', size=size, sha256=sha256,
                checkpoints=manifest['checkpoints'], files=len(data), partial=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    for op in ('pack', 'verify'):
        sub = commands.add_parser(op)
        sub.add_argument('job', choices=sorted(_PLANS))
        if op == 'verify':
            sub.add_argument('path')
            sub.add_argument('sha256')
    args = parser.parse_args()
    print(json.dumps(pack(args.job) if args.command == 'pack' else verify(args.path, args.job, args.sha256)))
