"""Retire redundant numbered worker checkpoints of a drained dual study.

Caller authenticates the SSH connection, checks the original devices and
excludes reattachment. Both R2 and the local terminal archive must survive.
Keep the worker endpoints, midpoints, optimizer receipts, logs and inputs.
"""
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dual_queue as d
from dual_report import require
from heads_replicates import read_archive, receipts
import retire_inputs


def _copies(files, hashes, spec, job):
    root = job['outputs'][0]
    require(root == '.neural/'+job['name'] and re.fullmatch(r'\.neural/[a-z][a-z0-9-]+', root)
            and job['args'][1] == root and job['args'][0].endswith('/native_trial.py'),
            'Expected a dedicated native job')
    keep = {spec.rounds // 2, spec.rounds}
    if _curve(job):
        keep.add(16)
    copies = {}
    for arm in spec.arms:
        require(re.fullmatch('[a-z][a-z0-9-]+', arm), 'Invalid lane')
        for i in range(spec.rounds):
            key = f'{arm}/{i:04d}'
            marker = json.loads(files[key+'.ready.json'])
            sha = hashes[key+'.pt']
            require(re.fullmatch('[0-9a-f]{64}', sha) and marker['files']['.pt'] == sha,
                    'Unverified checkpoint')
            if i + 1 not in keep:
                copies[root+'/'+key+'.pt'] = sha
    return copies


def _curve(job):
    return any(k in job['args'] for k in ('--curve-rounds', '--ordered-curve'))


def _verified(archive, path, expected):
    latest = archive._records()[-1]
    require(path.resolve(strict=True) == path.absolute() and path.is_file()
            and latest['complete'] and latest['sha256'] == expected and latest['size'] == path.stat().st_size,
            'Expected matching local and terminal R2 archives')
    # These ETags are change detectors for objects previously verified by
    # full readback. A changed or absent ETag blocks automatic retirement.
    head = archive.client.head_object(Bucket=archive.bucket, Key=archive._payload(latest))
    require(latest['etag'] and head.get('ETag') == latest['etag']
            and head.get('ContentLength') == latest['size'], 'Changed R2 payload')


def retire(ssh, attempt, spec, store, *, commit=None):
    """Preview or recheck a preview. Refuse chained, unverified or in-flight work."""
    attempt = Path(attempt)
    root = attempt.parent
    require(attempt.resolve(strict=True) == attempt.absolute() and root.parent == Path('.neural').resolve()
            and store.run == root.name == spec.root and re.fullmatch('attempt-[a-f0-9]{32}', attempt.name)
            and not (attempt/'sequence.json').exists() and
            (commit is None or re.fullmatch('[a-f0-9]{64}', commit)), 'Invalid attempt or preview')
    groups, launch, _ = d.plan(root)
    require(launch == spec.launch and [len(lane) for lane in groups] == [1, 1], 'Changed dual deployment')
    terminal = receipts(attempt/'campaign.log', attempt, study=spec)
    journal = json.loads((attempt/'outbox/uploads.json').read_bytes())['rows']
    require(all(r['record'] and r['item']['plan'] == launch and r['item']['job'] in terminal
                and r['item']['terminal'] is r['record']['complete']
                and r['item']['digest'] == r['record']['sha256'] for r in journal)
            and sorted((r['item']['job'], r['record']['sha256']) for r in journal if r['record']['complete'])
            == sorted(terminal.items()),
            'Expected drained local journal')
    targets, lanes = {}, []
    for slot, ((_, job),) in enumerate(groups):
        name = job['name']
        archive = d.QueueArchive(store, name, launch)
        path = attempt/(name+'.tar.gz')
        files, hashes = read_archive(path, job, terminal[name], extended=True, curve=_curve(job))
        targets[str(slot)] = _copies(files, hashes, spec, job)
        _verified(archive, path, terminal[name])
        lanes.append([name])
        del files, hashes
    command = retire_inputs._command([launch, lanes, targets, None, False, commit])
    return retire_inputs._execute(ssh, command, launch, False, commit)
