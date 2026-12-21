"""E1035. Retain the two final E991 recovery points after the E1010 handoff.

Operator library only. Inject the existing private Scratch CheckpointArchive.
Review preview(store, attempt, report_sha), then pass its sha256 as the
fourth argument to apply in a second invocation. A partial inventory fails
closed. Inspect any interrupted operation before further action. No active
worker, lease, upload queue or credential access.
"""
from contextlib import contextmanager, ExitStack
from datetime import datetime, timezone
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import re

import anchor_plan
from async_cloud import filename
from async_snapshot import Item, _claim, _encode
import credit_results as credit
from dual_report import require
import heads_replicates
from queue_archive import QueueArchive
import stream_space as space


BUCKET = 'trace7-neural-checkpoints'
RUN = 'cloud-credit-e991'
ROOT = f'checkpoints/{RUN}/scratch/v1/'
JOBS = ('credit-a', 'credit-b')
OLDER, FINAL = (19, 20), 21


def _hash(raw):
    return sha256(raw).hexdigest()


def _regular(path):
    require(path.is_file() and path.resolve(strict=True) == path and path.stat().st_nlink == 1,
            'Unsafe local handoff evidence')
    return path


@contextmanager
def _locked(store, attempt, report_sha):
    path = Path(attempt).absolute()
    require((store.bucket, store.run, store.lane, store.root) == (BUCKET, RUN, 'scratch', ROOT)
            and path == credit.plan.TARGET.absolute()/space.CREDIT_ATTEMPT == path.resolve(strict=True)
            and path.parent.name == RUN and tuple(credit.plan.SEEDS) == JOBS
            and re.fullmatch('[a-f0-9]{64}', report_sha or ''), 'Wrong E991 scope')
    with ExitStack() as locks:
        opened = []
        for folder in (path, path/'outbox'):
            name = _regular(folder/'uploads.lock')
            opened.append((name, locks.enter_context(_claim(folder))))

        def guard():
            require(all(os.path.samestat(_regular(p).stat(), os.fstat(f.fileno())) for p, f in opened),
                    'Lost journal lock')

        guard()
        yield path, guard
        guard()


def _handoff(path):
    """Require the independently pinned successor on the same two devices."""
    successor = anchor_plan.TARGET.absolute()/space.ANCHOR_ATTEMPT
    selection = _regular(path/'selection.json').read_bytes()
    following = _regular(successor/'selection.json').read_bytes()
    require(_hash(selection) == space.CREDIT_SELECTION and _hash(following) == space.ANCHOR_SELECTION,
            'Changed E991 or E1010 selection')
    old, new = json.loads(selection), json.loads(following)
    require(old['plan'] == credit.plan.LAUNCH and old['attempt'] == path.name and old['project'] == RUN
            and new['plan'] == anchor_plan.LAUNCH and new['attempt'] == successor.name
            and new['after'] == dict({k: v for k, v in old.items() if k != 'after'}, sha256=_hash(selection)),
            'Unexpected E1010 predecessor')
    claim = _regular(path/'claimed.json').read_bytes()
    ticket = json.loads(claim)
    require(_regular(successor/'claimed.json').read_bytes() == claim and ticket['scope'] is None
            and ticket['lease']['id'] == space.shared_failed.INSTANCE and ticket['lease']['gpus'] == 2,
            'Unconfirmed E1010 handoff')
    devices = None
    for where, launch in ((path, old['plan']), (successor, new['plan'])):
        row = json.loads(_regular(where/'deployed.json').read_bytes())
        if devices is None:
            devices = row['devices']
        require(len(set(devices)) == len(devices) == 2
                and row == dict(key=launch, attempt=where.name, devices=devices), 'Changed deployed devices')
    return dict(selection=_hash(selection), successor=_hash(following), claim=_hash(claim),
                devices=_hash(_encode(devices)))


def _receipts(path):
    """Reconcile the full durable publication journal with the campaign."""
    raw = _regular(path/'outbox'/'uploads.json').read_bytes()
    rows = json.loads(raw)['rows']
    require(raw == _encode(dict(version=1, rows=rows, sha256=_hash(_encode(rows))))
            and len(rows) == 2*FINAL, 'Expected closed E991 upload journal')
    log = _regular(path/'campaign.log')
    text = log.read_bytes()
    hashes = heads_replicates.receipts(log, path, study=credit.protocol())
    publications = text.decode('utf-8-sig').splitlines()
    jobs = {name: [] for name in JOBS}
    for row in rows:
        item = Item(**row['item'])
        name, step = item.job, item.step
        meta = item.metadata
        require(name == JOBS[item.slot] and item.plan == credit.plan.LAUNCH
                and item.name == filename(name, step) and item.size <= 768 << 20
                and item.terminal is (step == FINAL) and step == len(jobs[name])+1
                and type(meta) is dict and meta['attempt'] == path.name
                and type(meta['count']) is int and 0 < meta['count'] <= 480
                and re.fullmatch('[a-f0-9]{32}', meta['md5'])
                and _encode(row['record']) == _encode(dict(step=step, complete=item.terminal, sha256=item.digest)),
                'Changed, pending or misassigned snapshot')
        verb = 'completed' if item.terminal else 'backed up'
        prefix = f"{name} {verb} {step} {meta['count']} {item.digest} "
        require(sum(line.startswith(prefix) for line in publications) == 1,
                'Missing or repeated campaign receipt')
        jobs[name].append(item)
    for name, items in jobs.items():
        final = items[-1]
        require(len(items) == FINAL and final.metadata['count'] == 480 and hashes[name] == final.digest,
                'Incomplete E991 campaign')
    return jobs, dict(journal=_hash(raw), campaign=_hash(text))


def _local(path, report_sha):
    handoff = _handoff(path)
    jobs, evidence = _receipts(path)
    raw = _regular(path/'credit.verified.json').read_bytes()
    require(_hash(raw) == report_sha, 'Unreviewed E991 report')
    result = credit.report(path)
    require(_encode(result) == _encode(json.loads(raw)) and result['games'] == 414720,
            'Changed E991 terminal verification')
    require(len(result['devices']) == 2, 'Missing E991 device')
    for slot, row in enumerate(result['devices']):
        name = JOBS[slot]
        final = jobs[name][-1]
        archive = _regular(path/(name+'.tar.gz'))
        with archive.open('rb') as f:
            require(row['slot'] == slot and row['job'] == name and row['games'] == 207360
                    and row['archive'] == final.digest and archive.stat().st_size == final.size
                    and file_digest(f, 'sha256').hexdigest() == final.digest, 'Wrong E991 archive')
    return jobs, dict(**handoff, **evidence, report=report_sha)


def _utc(value):
    require(isinstance(value, datetime) and value.utcoffset() is not None, 'Missing R2 time zone')
    return value.astimezone(timezone.utc)


def _tag(value):
    require(isinstance(value, str) and re.fullmatch(r'("?)[a-f0-9]{32}(?:-[1-9][0-9]*)?\1', value),
            'Invalid R2 ETag')
    return value.strip('"')


def _head(store, key):
    head = store.client.head_object(Bucket=BUCKET, Key=key)
    etag = head['ETag']
    require(_tag(etag) and type(head['ContentLength']) is int,
            'Invalid R2 object identity')
    return dict(etag=etag, size=head['ContentLength'], head_time=_utc(head['LastModified']).isoformat())


def _inventory(store, jobs, *, retained=False):
    rows = {}
    for name in JOBS:
        archive = QueueArchive(store, name, credit.plan.LAUNCH)
        expected = {}
        for step in ((FINAL,) if retained else (*OLDER, FINAL)):
            item = jobs[name][step-1]
            marker = archive._marker(step)
            require(marker['complete'] is item.terminal and marker['sha256'] == item.digest
                    and marker['size'] == item.size, 'Changed queue marker or publication')
            expected[archive._key(step)] = ('marker', step, len(_encode(marker)), None)
            expected[archive._payload(marker)] = ('payload', step, item.size, marker['etag'])
        page = store.client.list_objects_v2(Bucket=BUCKET, Prefix=archive.root, MaxKeys=16)
        objects = page.get('Contents', [])
        require(page.get('IsTruncated') is False and page.get('KeyCount') == len(objects) == len(expected)
                and {o['Key'] for o in objects} == expected.keys(), 'Incomplete or unexpected R2 inventory')
        for entry in objects:
            key = entry['Key']
            kind, step, size, tag = expected[key]
            head = _head(store, key)
            listed = _utc(entry['LastModified'])
            # HTTP Last-Modified can truncate the fractional part of the LIST time.
            # Keep both original precisions in the reviewed snapshot.
            require(head['size'] == entry['Size'] == size and _tag(head['etag']) == _tag(entry['ETag'])
                    and (kind == 'marker' or _tag(tag) == _tag(head['etag']))
                    and head['head_time'] in (listed.isoformat(), listed.replace(microsecond=0).isoformat()),
                    'R2 listing, HEAD or receipt mismatch')
            rows[key] = dict(job=name, kind=kind, step=step, list_time=listed.isoformat(), **head)
    return rows


def _review(store, path, report_sha):
    jobs, evidence = _local(path, report_sha)
    rows = _inventory(store, jobs)
    doc = dict(bucket=BUCKET, run=RUN, attempt=path.name, launch=credit.plan.LAUNCH,
               evidence=evidence, objects=rows)
    old = [r for r in rows.values() if r['step'] in OLDER]
    require(len(rows) == 12 and len(old) == 8, 'Wrong retirement set')
    return jobs, dict(doc, sha256=_hash(_encode(doc)), retire_bytes=sum(r['size'] for r in old))


def preview(store, attempt, report_sha):
    """Read all identities without requesting an object change."""
    with _locked(store, attempt, report_sha) as (path, _):
        return _review(store, path, report_sha)[1]


def _absent(store, key):
    try:
        store.client.head_object(Bucket=BUCKET, Key=key)
    except Exception as exc:
        response = getattr(exc, 'response', {})
        if (response.get('Error', {}).get('Code') in ('404', 'NoSuchKey', 'NotFound')
                and response.get('ResponseMetadata', {}).get('HTTPStatusCode') == 404):
            return
        raise
    raise ValueError('Retired object still present')


def apply(store, attempt, report_sha, reviewed_sha):
    """Rebuild the exact reviewed inventory under both original locks before deletion."""
    require(re.fullmatch('[a-f0-9]{64}', reviewed_sha or ''), 'Missing preview SHA-256')
    with _locked(store, attempt, report_sha) as (path, guard):
        jobs, review = _review(store, path, report_sha)
        require(review['sha256'] == reviewed_sha, 'Changed preview')
        rows = review['objects']
        keep = {k: v for k, v in rows.items() if v['step'] == FINAL}
        removed = []
        # Verify all four payload absences before deleting any publication marker.
        for kind in ('payload', 'marker'):
            for key, row in keep.items():
                require(_head(store, key).items() <= row.items(), 'Changed protected recovery point')
            for key, row in sorted(rows.items()):
                if row['kind'] != kind or row['step'] not in OLDER:
                    continue
                guard()
                head = _head(store, key)
                require(head.items() <= row.items(), 'Changed retirement target')
                response = store.client.delete_object(Bucket=BUCKET, Key=key, IfMatch=row['etag'])
                require(response['ResponseMetadata']['HTTPStatusCode'] == 204, 'Unconfirmed conditional delete')
                removed.append(key)
            for key in removed:
                _absent(store, key)
        require(len(removed) == 8 and len(keep) == 4 and _inventory(store, jobs, retained=True) == keep,
                'Changed terminal objects after retirement')
        return dict(preview=reviewed_sha, retired=removed, bytes=review['retire_bytes'], retained=keep)
