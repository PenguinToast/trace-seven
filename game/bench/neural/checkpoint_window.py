"""Experimental sparse restart for two alternating, independent Scratch learners.

A window describes the original committed prefix. The caller authenticates
the snapshot and supplies its manifest digest separately. Omitted weights
have a historical commitment, never a measured file hash. Keep all round
evidence, both learners' current optimizer states and each scored model.
The v2 transport binds a single job and terminal state. Ordinary dense
queue jobs and the v1 offline rehearsal retain their original checks.
"""
from hashlib import sha256
import json
import os
import re
from unittest.mock import patch


def require(test, reason):
    if not test:
        raise ValueError(reason)


def retention(count, *, rounds=40, mid=16):
    require(type(count) is int and type(rounds) is int and type(mid) is int
            and 1 <= count <= 2*rounds and 0 < mid < rounds <= 40, 'Invalid dual progress')
    return {'scratch.pt'} | {
        f'lane{lane}/{n-1:04d}.pt'
        for lane, tip in enumerate(((count+1)//2, count//2))
        for n in {mid, tip} if 0 < n <= tip
    }


def regular(path):
    require(path.is_file() and path.resolve() == path.absolute(), 'Missing or unsafe evidence '+str(path))
    return path


def digest(path):
    return sha256(regular(path).read_bytes()).hexdigest()


def committed(root, count, *, rounds=40, mid=16):
    """Read the original raw receipts in commit order, including flags and RNG."""
    keep = retention(count, rounds=rounds, mid=mid)
    markers, omitted = {}, {}
    for j in range(count):
        stem = f'lane{j%2}/{j//2:04d}'
        data = regular(root/(stem+'.ready.json')).read_bytes()
        row = json.loads(data)
        weight = row['files']['.pt']
        require(re.fullmatch('[0-9a-f]{64}', weight) and
                [r['iteration'] for r in row['log'] if 'iteration' in r] == [j//2],
                'Changed policy commitment')
        markers[stem] = sha256(data).hexdigest()
        if stem+'.pt' not in keep:
            omitted[stem+'.pt'] = weight
    return dict(version=1, count=count, rounds=rounds, mid=mid, initial=digest(root/'scratch.pt'),
                markers=markers, omitted=omitted)


def checked(root, pin, *, rounds=40, mid=16, job_sha256=None):
    raw = regular(root/'window.json').read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed restore manifest')
    record = json.loads(raw)
    count = record['count']
    expected = committed(root, count, rounds=rounds, mid=mid)
    if job_sha256 is not None:
        require(re.fullmatch('[0-9a-f]{64}', job_sha256), 'Invalid job digest')
        expected.update(version=2, job_sha256=job_sha256, terminal=False)
        require(raw == json.dumps(expected, sort_keys=True, separators=(',', ':')).encode(),
                'Changed sparse job, terminal state or restore prefix')
    require(record == expected, 'Changed restore prefix')
    for stem in record['markers']:
        path = root/(stem+'.pt')
        if stem+'.pt' in record['omitted']:
            require(not os.path.lexists(path), 'Unexpected omitted file')
        else:
            row = json.loads(regular(root/(stem+'.ready.json')).read_bytes())
            require(digest(path) == row['files']['.pt'], 'Changed restart or scored checkpoint')
    return record


def evidence(folder, i):
    """Original queue_native artifacts other than a deliberately retired .pt."""
    stem = folder/f'{i:04d}'
    actual = {k: digest(stem.with_suffix(k)) for k in ('.json', '.choices.json', '.audit.json')}
    for k in ('.provisional.json', '.disputed.json', '.disputes.json'):
        path = stem.with_suffix(k)
        if os.path.lexists(path):
            actual[k] = digest(path)
    return actual


def prefix(folder, identity, count, *, pin, mid, job_sha256=None):
    """Validate both archived and subsequent full commits before the first collector."""
    import queue_native as queue
    manifest = checked(folder.parent, pin, rounds=count, mid=mid, job_sha256=job_sha256)
    completed = []
    markers = sorted(folder.glob('*.ready.json'))
    require(folder.name in ('lane0', 'lane1') and len(markers) <= count, 'Unexpected lane')
    for i, marker in enumerate(markers):
        require(marker.name == f'{i:04d}.ready.json', 'Noncontiguous resume')
        row = json.loads(regular(marker).read_bytes())
        files = row['files'].copy()
        if f'{folder.name}/{i:04d}.pt' in manifest['omitted']:
            del files['.pt']
            actual = evidence(folder, i)
            actual['args.json'] = digest(folder/'args.json')
            for tag in ('retry', 'referee', 'combined'):
                path = folder/f'{i:04d}.{tag}.json'
                if os.path.lexists(path):
                    actual[path.name] = digest(path)
        else:
            # Includes queue_catalogue's repair and argument checks.
            actual = queue.artifacts(folder, i)
        require(row['identity'] == identity and files == actual
                and [r['iteration'] for r in row['log'] if 'iteration' in r] == [i]
                and row['log'][-1].get('total_s'), 'Changed iteration evidence')
        completed.append(row)
    require(not completed or f'{folder.name}/{len(completed)-1:04d}.pt' not in manifest['omitted'],
            'Missing current optimizer')
    return completed


def reviewer(root, pin, *, rounds, mid, job_sha256=None):
    """Keep the ordinary round checker. Compare only materialized files on sparse rows."""
    import panel_pair_proof as proof
    manifest = checked(root, pin, rounds=rounds, mid=mid, job_sha256=job_sha256)

    def review(folder, i, spec, marker):
        require(folder.parent == root and folder.name in ('lane0', 'lane1'), 'Wrong proof lane')
        if f'{folder.name}/{i:04d}.pt' not in manifest['omitted']:
            return proof._round(folder, i, spec, marker)
        files = marker['files'].copy()
        require(files.pop('.pt') == manifest['omitted'][f'{folder.name}/{i:04d}.pt'],
                'Changed historical commitment')
        with patch.object(proof, 'artifacts', evidence):
            return proof._round(folder, i, spec, dict(marker, files=files))
    return review
