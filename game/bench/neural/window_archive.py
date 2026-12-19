"""Self-contained sparse snapshots for the explicitly opted-in duplex curve.

Only the authenticated restore prefix may have missing historical weights.
Archive validation reports commitments separately from hashes of present files.
"""
import gzip
from hashlib import sha256
import io
import json
import os
from pathlib import Path
import re
import tarfile

import checkpoint_window as window
from checkpoint_window import require


def encode(doc):
    return json.dumps(doc, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()


def _scope(job, rounds):
    root = '.neural/'+job['name']
    args = job['args']
    require(re.fullmatch('[a-z][a-z0-9-]{1,79}', job['name'])
            and job['outputs'] == [root, root+'-controls']
            and len(args) >= 4 and args[0].endswith('/native_trial.py') and args[1:3] == [root, '--window-curve']
            and args[3] in ('40', str(rounds)), 'Expected a window curve')
    return root


def _document(job, terminal, record):
    return dict(record, version=2, job_sha256=sha256(encode(job)).hexdigest(), terminal=terminal)


def _unique(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs), 'Duplicate receipt field')
    return obj


def _required(complete, rounds, mid):
    names = {'scratch.pt', 'queue.json', 'experiment.json', 'lane0-workload.json', 'lane1-workload.json'}
    if complete:
        names.update(('study.json', 'lane0.log', 'lane1.log'))
        panels = ['direct', *(f'lane{i}-{n}' for i in (0, 1) for n in (mid, rounds))]
        for panel in panels:
            names.update((panel+'/plan.json', panel+'/report.json'))
            names.update(f'{panel}/{name}.{ext}' for name in ('hard', 'medium', 'guarded', 'past')
                         for ext in ('log', 'jsonl'))
    return names


def _receipt(name):
    return name.endswith('.ready.json') and name.split('/')[-1] != 'panel.ready.json'


def _record(job, complete, rounds, mid, hashes, receipts, missing=None):
    """Reconstruct the window solely from original receipts and physical evidence."""
    count = len(receipts)
    keep = window.retention(count, rounds=rounds, mid=mid)
    require(type(complete) is bool and (not complete or count == rounds*2), 'Incomplete terminal curve')
    require(_required(complete, rounds, mid) <= hashes.keys(), 'Missing restore or evaluation evidence')
    controls = [k for k in hashes if k.startswith(job['outputs'][1]+'/')]
    require(len(controls) == (4 if complete else 0)
            and all(re.fullmatch(r'.*/dev/[0-9a-f]{64}\.json', k) for k in controls),
            'Invalid reference control cache')
    markers, omitted = {}, {}
    numbered = set()
    for j in range(count):
        lane, number = f'lane{j%2}', f'{j//2:04d}'
        stem = lane+'/'+number
        require(stem in receipts, 'Invalid alternating committed prefix')
        raw = receipts[stem]
        markers[stem] = sha256(raw).hexdigest()
        row = json.loads(raw, object_pairs_hook=_unique)
        require(isinstance(row, dict) and isinstance(row.get('files'), dict)
                and isinstance(row.get('log'), list) and all(isinstance(r, dict) for r in row['log'])
                and encode([r['iteration'] for r in row['log'] if 'iteration' in r]) == encode([j//2]),
                'Changed iteration receipt')
        identity = row.get('identity')
        require(isinstance(identity, dict) and identity.get('initial') == hashes['scratch.pt']
                and identity.get('experiment') == hashes['experiment.json']
                and identity.get('workload') == hashes[lane+'-workload.json'],
                'Changed initial model, experiment or schedule')
        files = row['files']
        weight = files.get('.pt')
        require(isinstance(weight, str) and re.fullmatch('[0-9a-f]{64}', weight)
                and weight != sha256(b'').hexdigest(), 'Invalid weight commitment')
        if stem+'.pt' not in keep:
            omitted[stem+'.pt'] = weight
        required = {ext: stem+ext for ext in ('.choices.json', '.audit.json', '.json')}
        required['args.json'] = lane+'/args.json'
        for ext in ('.provisional.json', '.disputed.json', '.disputes.json',
                    '.retry.json', '.referee.json', '.combined.json'):
            if stem+ext in hashes:
                key = number+ext if ext in ('.retry.json', '.referee.json', '.combined.json') else ext
                required[key] = stem+ext
        require(set(files) == set(required) | {'.pt'}
                and all(path in hashes and files[key] == hashes[path] for key, path in required.items()),
                'Changed committed evidence '+stem)
        numbered.update(required.values())
        if stem+'.pt' in hashes:
            require(weight == hashes[stem+'.pt'], 'Changed committed model '+stem)
    # On the worker, even newly superseded checkpoints must still hash correctly.
    # In the archive, all superseded weights must have been omitted.
    absent = set(omitted) if missing is None else set(missing)
    require((missing is None or missing.items() <= omitted.items())
            and {k for k in hashes if k.endswith('.pt')}
            == keep | (omitted.keys() - absent), 'Missing or unexpected model')
    require(all(k in numbered or not re.search(r'(?:^|/)\d+\.', k) for k in hashes
                if not k.endswith('.pt') and k not in controls),
            'Uncommitted numbered output')
    return _document(job, complete, dict(count=count, rounds=rounds, mid=mid,
                     initial=hashes['scratch.pt'], markers=markers, omitted=omitted))


def _digest(path):
    h = sha256()
    with window.regular(path).open('rb') as f:
        while data := f.read(1024**2):
            h.update(data)
    return h.hexdigest()


def _restored(root, job, count, rounds, mid):
    path = root/'window.json'
    if not os.path.lexists(path):
        return {}
    raw = window.regular(path).read_bytes()
    saved = json.loads(raw)
    require(isinstance(saved, dict) and type(saved.get('count')) is int and saved['count'] <= count,
            'Regressed restore prefix')
    prefix = window.committed(root, saved['count'], rounds=rounds, mid=mid)
    require(raw == encode(_document(job, False, prefix)), 'Changed restore commitments')
    return prefix['omitted']


def _key(name, root):
    """Archives and local files use the same namespace relative to the training output."""
    require(name.startswith((root+'/', root+'-controls/'))
            and re.fullmatch(r'\.neural/(?:[\w-][.\w-]*/)*[\w-][.\w-]*\.(pt|jsonl?|log)', name),
            'Undeclared output')
    return name.removeprefix(root+'/')


def native_snapshot(spec, complete, previous, packer, *, rounds=40, mid=16):
    """Freeze the same committed files as queue_pack, with a new in-tar window."""
    root = Path(_scope(spec, rounds))
    marks = packer['committed'](root, True)
    count = len(marks)
    require(type(previous) is int and 0 <= previous <= count and type(complete) is bool,
            'Regressed marker count')
    if not complete and count == previous:
        return dict(count=count)
    missing = _restored(root, spec, count, rounds, mid)
    hashes, receipts, rest = {}, {}, []
    for output in spec['outputs'][:2 if complete else 1]:
        folder = Path(output)
        require(not folder.is_symlink() and not any(p.is_symlink() for p in folder.rglob('*')),
                'Unsafe window path')
        for path in packer['members'](folder, True, marks, complete):
            if path == root/'window.json':
                continue
            key = _key(path.as_posix(), root.as_posix())
            if _receipt(key):
                receipts[key.removesuffix('.ready.json')] = window.regular(path).read_bytes()
            else:
                require(path.stat().st_size or key.endswith('.log') and not complete, 'Empty evidence')
                hashes[key] = _digest(path)
            if path.suffix != '.pt':
                rest.append(path)
    require(len(receipts) == count, 'Changed marker set')
    record = _record(spec, complete, rounds, mid, hashes, receipts, missing)
    weights = [root/'scratch.pt'] + [root/(s+'.pt') for s in record['markers'] if s+'.pt' not in record['omitted']]
    log = window.regular(Path('reports')/(spec['name']+'.log'))
    require(not complete or log.stat().st_size > 0, 'Empty terminal log')
    target = Path('snapshot.tar.gz')
    require(not target.is_symlink(), 'Unsafe snapshot destination')
    with target.open('wb') as raw, gzip.GzipFile(filename='', mode='wb', fileobj=raw,
                                                  mtime=0, compresslevel=1) as compressed:
        with tarfile.open(fileobj=compressed, mode='w', dereference=True) as tar:
            for path in (*weights, log, *rest):
                tar.add(path, recursive=False)
            data = encode(record)
            info = tarfile.TarInfo((root/'window.json').as_posix())
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
    return dict(count=count, sha256=_digest(target))


def validate(path, job, *, terminal=None, rounds=40, mid=16):
    """Operator only. Never extract, deserialize models or execute archive contents."""
    import snapshot_delta as archive

    root = _scope(job, rounds)
    log = 'reports/'+job['name']+'.log'
    seen, hashes, receipts, raw = set(), {}, {}, None
    with archive._input(path) as stream:
        while True:
            block = archive._read(stream, 512)
            if block == bytes(512):
                tail = stream.read(10241)
                require(512 <= len(tail) <= 10240 and not any(tail) and stream.tell() % 10240 == 0,
                        'Invalid archive trailer')
                break
            member, _ = archive._header(stream, block)
            name = member.name
            require(name not in seen and len(seen) < 2048 and member.size <= 64 << 20
                    and stream.tell()+member.size <= 3072 << 20, 'Duplicate or oversized archive member')
            seen.add(name)
            key = name if name == log else _key(name, root)
            if key == 'window.json' or _receipt(key):
                require(member.size <= 1 << 20 and len(receipts) <= 80, 'Oversized window or receipt')
                data = archive._read(stream, member.size)
                if key == 'window.json':
                    raw = data
                else:
                    receipts[key.removesuffix('.ready.json')] = data
            else:
                h = sha256()
                archive._copy(stream, member.size, h.update)
                require(member.size or key.endswith('.log'), 'Empty evidence')
                hashes[key] = h.hexdigest()
            require(not any(archive._read(stream, -member.size % 512)), 'Invalid archive padding')
    require(log in seen and raw is not None, 'Missing window or log')
    saved = json.loads(raw)
    require(isinstance(saved, dict) and type(saved.get('terminal')) is bool
            and (terminal is None or saved['terminal'] is terminal), 'Unexpected terminal state')
    if saved['terminal']:
        require(all(hashes[name] != sha256(b'').hexdigest() for name in hashes if name.endswith('.log')),
                'Empty terminal log')
    record = _record(job, saved['terminal'], rounds, mid, hashes, receipts)
    require(raw == encode(record), 'Changed window manifest')
    return record
