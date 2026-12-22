"""Retain both terminal recovery points after a pinned two-device handoff.

Operator library only. Inject the existing private Scratch CheckpointArchive.
Review preview(store, attempt, report_sha), then pass its sha256 as the
fourth argument to apply in a second invocation. A partial inventory fails
closed. Inspect any interrupted operation before further action. No active
worker, lease, upload queue or credential access.
"""
from contextlib import contextmanager, ExitStack
from dataclasses import dataclass
from datetime import datetime, timezone
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import re
from types import ModuleType

import anchor_plan
import anchor_results as anchor
import cache_plan
from async_cloud import filename
from async_snapshot import Item, _claim, _encode
import credit_results as credit
from dual_report import require
import heads_replicates
from queue_archive import QueueArchive
import stream_space as space


BUCKET = 'trace7-neural-checkpoints'
FIRST_WAVE_SELECTION = '992be366bc8e5d571777909dc60fdb752ebee02cfb1dc586b77f44d3a95ff2db'
PLACEMENT_ATTEMPT = 'attempt-63734758843440e6923ae805e6b6ee5e'
PLACEMENT_SELECTION = '00d9044d3f512414da23f6b7c6d2e347e27edb3825f9557dae58eacbabc577f7'
SWEEP_ATTEMPT = 'attempt-c804e8dbce1f407291d42e6d15e97081'
SWEEP_SELECTION = '658167b2fcfa66699bfb86118e98a59803008a98cbf462a4c78e6f62e7f50bf3'
CACHE_ATTEMPT = 'attempt-fa68ec0aeee54ab2837aef97c11e2dd2'
CACHE_SELECTION = 'c0644a44cdc27a4fa154df33c475fd5e2af8cc15fe04f630e4015681b85ccef0'


@dataclass(frozen=True)
class Scope:
    run: str
    reader: ModuleType
    attempt: str
    selection: str
    following: ModuleType
    successor: str
    following_selection: str
    jobs: tuple[str, str]
    updates: int
    finals: tuple[int, int]

    def terminal(self, name):
        return self.finals[self.jobs.index(name)]

    def older(self, name):
        end = self.terminal(name)
        return end-2, end-1


def _scope(run):
    # Explicitly allow only reviewed pairs. Never derive deletion bounds,
    # successor identity or plan from a listing or worker-provided journal.
    if run == 'cloud-credit-e991':
        return Scope(run, credit, space.CREDIT_ATTEMPT, space.CREDIT_SELECTION,
                     anchor_plan, space.ANCHOR_ATTEMPT, space.ANCHOR_SELECTION,
                     ('credit-a', 'credit-b'), 480, (21, 21))
    if run == 'cloud-anchor-e1010':
        return Scope(run, anchor, space.ANCHOR_ATTEMPT, space.ANCHOR_SELECTION,
                     cache_plan, CACHE_ATTEMPT, CACHE_SELECTION, ('anchor-a', 'anchor-b'), 80, (6, 6))
    if run == 'cloud-cache-e1027':
        import cache_results
        import context_plan
        return Scope(run, cache_results, CACHE_ATTEMPT, CACHE_SELECTION,
                     context_plan, space.CONTEXT_ATTEMPT, space.CONTEXT_SELECTION,
                     ('cache-a', 'cache-b'), 480, (21, 21))
    if run == 'cloud-context-e1047':
        import context_results
        import placement_plan
        return Scope(run, context_results, space.CONTEXT_ATTEMPT, space.CONTEXT_SELECTION,
                     placement_plan, PLACEMENT_ATTEMPT, PLACEMENT_SELECTION,
                     ('context-a', 'context-b'), 80, (6, 6))
    if run == 'cloud-placement-e1056':
        import placement_results
        import sweep_plan
        return Scope(run, placement_results, PLACEMENT_ATTEMPT, PLACEMENT_SELECTION,
                     sweep_plan, SWEEP_ATTEMPT, SWEEP_SELECTION, ('placement-a', 'placement-b'), 80, (6, 6))
    if run == 'cloud-sweep-e1100':
        import sweep_results
        import age_plan
        # Both learners completed 480 updates. B published one fewer generation.
        return Scope(run, sweep_results, SWEEP_ATTEMPT, SWEEP_SELECTION,
                     age_plan, space.AGE_ATTEMPT, space.AGE_SELECTION,
                     ('sweep-a', 'sweep-b'), 480, (21, 20))
    if run == 'cloud-age-e1115':
        import age_results
        import sustain_plan
        return Scope(run, age_results, space.AGE_ATTEMPT, space.AGE_SELECTION,
                     sustain_plan, space.SUSTAIN_ATTEMPT, space.SUSTAIN_SELECTION,
                     ('age-a', 'age-b'), 80, (6, 6))
    if run == space.SUSTAIN:
        import sustain_results
        import lag_plan
        return Scope(run, sustain_results, space.SUSTAIN_ATTEMPT, space.SUSTAIN_SELECTION,
                     lag_plan, space.LAG_ATTEMPT, space.LAG_SELECTION,
                     ('sustain-a', 'sustain-b'), 480, (21, 20))
    if run == space.LAG:
        import lag_results
        import route_plan
        return Scope(run, lag_results, space.LAG_ATTEMPT, space.LAG_SELECTION,
                     route_plan, space.ROUTE_ATTEMPT, space.ROUTE_SELECTION,
                     ('lag-a', 'lag-b'), 80, (6, 6))
    if run == space.GROW:
        import grow_results
        import mixed_deploy
        import mixed_follow
        import reach_follow
        return Scope(run, grow_results, mixed_follow.ATTEMPT, mixed_follow.SELECTION,
                     mixed_deploy, reach_follow.ATTEMPT, reach_follow.SELECTION,
                     ('grow-a', 'grow-b'), 480, (21, 21))
    if run == space.REACH:
        import reach_results
        import stitch_follow
        import ascent_follow
        return Scope(run, reach_results, stitch_follow.ATTEMPT, stitch_follow.SELECTION,
                     stitch_follow.plan, ascent_follow.ATTEMPT, ascent_follow.SELECTION,
                     ('reach-a', 'reach-b'), 480, (21, 21))
    if run == space.STITCH:
        import stitch_results
        import ascent_follow
        import sequence_follow
        return Scope(run, stitch_results, ascent_follow.ATTEMPT, ascent_follow.SELECTION,
                     ascent_follow.plan, sequence_follow.ATTEMPT, sequence_follow.SELECTION,
                     ('stitch-a', 'stitch-b'), 80, (6, 6))
    if run == space.ASCENT:
        import ascent_results
        import sequence_follow
        import unroll_follow
        return Scope(run, ascent_results, sequence_follow.ATTEMPT, sequence_follow.SELECTION,
                     sequence_follow.plan, unroll_follow.ATTEMPT, unroll_follow.SELECTION,
                     ('ascent-a', 'ascent-b'), 480, (21, 21))
    if run == space.SEQUENCE:
        import sequence_results
        import cadence_follow
        import after_cadence
        return Scope(run, sequence_results, cadence_follow.ATTEMPT, cadence_follow.SELECTION,
                     cadence_follow.plan, after_cadence.ATTEMPT, after_cadence.SELECTION,
                     ('sequence-a', 'sequence-b'), 80, (6, 6))
    if run == space.CADENCE:
        import cadence_results
        import after_cadence
        import after_unroll
        return Scope(run, cadence_results, after_cadence.ATTEMPT, after_cadence.SELECTION,
                     after_cadence.plan, after_unroll.ATTEMPT, after_unroll.SELECTION,
                     ('cadence-a', 'cadence-b'), 80, (6, 6))
    if run == space.UNROLL:
        import unroll_results
        import after_unroll
        import traverse_parents
        # Both jobs backed up 80 updates at step 5 before publishing the terminal step 6.
        return Scope(run, unroll_results, after_unroll.ATTEMPT, after_unroll.SELECTION,
                     after_unroll.plan, traverse_parents.ATTEMPT, traverse_parents.SELECTION,
                     ('unroll-a', 'unroll-b'), 80, (6, 6))
    if run == space.SUMMIT:
        import summit_results
        import traverse_parents
        import outlook_plan
        import after_outlook
        # Traverse inherited Summit's optimizers. Outlook inherited its lease first.
        return Scope(run, summit_results, traverse_parents.ATTEMPT, traverse_parents.SELECTION,
                     outlook_plan, after_outlook.ATTEMPT, after_outlook.SELECTION,
                     ('summit-a', 'summit-b'), 480, (22, 22))
    if run == space.OUTLOOK:
        import outlook_results
        import after_outlook
        import fork_assignment
        return Scope(run, outlook_results, after_outlook.ATTEMPT, after_outlook.SELECTION,
                     after_outlook.plan, fork_assignment.ATTEMPT, fork_assignment.SELECTION,
                     ('outlook-a', 'outlook-b'), 80, (6, 6))
    if run == space.TRAVERSE:
        import traverse_results
        import fork_assignment
        import fork_plan
        # Both jobs reuse the original names under a different plan and prefix.
        return Scope(run, traverse_results, fork_assignment.ATTEMPT, fork_assignment.SELECTION,
                     fork_plan.course(0), 'attempt-4651092d9e523debce3c8e3419779656', FIRST_WAVE_SELECTION,
                     ('traverse-a', 'traverse-b'), 480, (21, 21))
    raise ValueError('Unknown retirement scope')


def _hash(raw):
    return sha256(raw).hexdigest()


def _regular(path):
    require(path.is_file() and path.resolve(strict=True) == path and path.stat().st_nlink == 1,
            'Unsafe local handoff evidence')
    return path


@contextmanager
def _locked(store, attempt, report_sha):
    spec = _scope(store.run)
    root = f'checkpoints/{spec.run}/scratch/v1/'
    path = Path(attempt).absolute()
    require((store.bucket, store.run, store.lane, store.root) == (BUCKET, spec.run, 'scratch', root)
            and path == spec.reader.plan.TARGET.absolute()/spec.attempt == path.resolve(strict=True)
            and path.parent.name == spec.run and tuple(spec.reader.plan.SEEDS) == spec.jobs
            and re.fullmatch('[a-f0-9]{64}', report_sha or ''), 'Wrong campaign scope')
    with ExitStack() as locks:
        opened = []
        for folder in (path, path/'outbox'):
            name = _regular(folder/'uploads.lock')
            opened.append((name, locks.enter_context(_claim(folder))))

        def guard():
            require(all(os.path.samestat(_regular(p).stat(), os.fstat(f.fileno())) for p, f in opened),
                    'Lost journal lock')

        guard()
        yield path, guard, spec
        guard()


def _handoff(path, spec):
    """Require the independently pinned successor on the same two devices."""
    successor = spec.following.TARGET.absolute()/spec.successor
    selection = _regular(path/'selection.json').read_bytes()
    following = _regular(successor/'selection.json').read_bytes()
    require(_hash(selection) == spec.selection and _hash(following) == spec.following_selection,
            'Changed handoff selection')
    old, new = json.loads(selection), json.loads(following)
    require(old['plan'] == spec.reader.plan.LAUNCH and old['attempt'] == path.name and old['project'] == spec.run
            and new['plan'] == spec.following.LAUNCH and new['project'] == successor.parent.name
            and new['attempt'] == successor.name
            and new['after'] == dict({k: v for k, v in old.items() if k != 'after'}, sha256=_hash(selection)),
            'Successor does not identify the completed experiment')
    claim = _regular(path/'claimed.json').read_bytes()
    ticket = json.loads(claim)
    require(_regular(successor/'claimed.json').read_bytes() == claim and ticket['scope'] is None
            and ticket['lease']['id'] == space.shared_failed.INSTANCE and ticket['lease']['gpus'] == 2,
            'Unconfirmed successor handoff')
    devices = None
    for where, launch in ((path, old['plan']), (successor, new['plan'])):
        row = json.loads(_regular(where/'deployed.json').read_bytes())
        if devices is None:
            devices = row['devices']
        require(len(set(devices)) == len(devices) == 2
                and row == dict(key=launch, attempt=where.name, devices=devices), 'Changed deployed devices')
    return dict(selection=_hash(selection), successor=_hash(following), claim=_hash(claim),
                devices=_hash(_encode(devices)))


def _receipts(path, spec):
    """Reconcile the full durable publication journal with the campaign."""
    raw = _regular(path/'outbox'/'uploads.json').read_bytes()
    rows = json.loads(raw)['rows']
    require(raw == _encode(dict(version=1, rows=rows, sha256=_hash(_encode(rows))))
            and len(rows) == sum(spec.finals), 'Expected closed campaign upload journal')
    log = _regular(path/'campaign.log')
    text = log.read_bytes()
    hashes = heads_replicates.receipts(log, path, study=spec.reader.protocol())
    publications = text.decode('utf-8-sig').splitlines()
    jobs = {name: [] for name in spec.jobs}
    for row in rows:
        item = Item(**row['item'])
        name, step = item.job, item.step
        meta = item.metadata
        require(type(item.slot) is int and item.slot in (0, 1) and name == spec.jobs[item.slot]
                and item.plan == spec.reader.plan.LAUNCH
                and item.name == filename(name, step) and item.size <= 768 << 20
                and item.terminal is (step == spec.terminal(name)) and step == len(jobs[name])+1
                and type(meta) is dict and meta['attempt'] == path.name
                and type(meta['count']) is int and 0 < meta['count'] <= spec.updates
                and re.fullmatch('[a-f0-9]{32}', meta['md5'])
                and _encode(row['record']) == _encode(dict(step=step, complete=item.terminal, sha256=item.digest)),
                'Changed, pending or misassigned snapshot')
        verb = 'completed' if item.terminal else 'backed up'
        prefix = f"{name} {verb} {step} {meta['count']} {item.digest} "
        require(sum(line.startswith(prefix) for line in publications) == 1,
                'Missing or repeated campaign receipt')
        jobs[name].append(item)
    for name, items in jobs.items():
        require(len(items) == spec.terminal(name) and items[-1].terminal
                and items[-1].metadata['count'] == spec.updates and hashes[name] == items[-1].digest,
                'Incomplete campaign')
    return jobs, dict(journal=_hash(raw), campaign=_hash(text))


def _local(path, report_sha, spec):
    handoff = _handoff(path, spec)
    jobs, evidence = _receipts(path, spec)
    raw = _regular(path/(spec.jobs[0].removesuffix('-a')+'.verified.json')).read_bytes()
    require(_hash(raw) == report_sha, 'Unreviewed campaign report')
    result = spec.reader.report(path)
    require(_encode(result) == _encode(json.loads(raw)) and result['games'] == spec.updates*432*2,
            'Changed campaign terminal verification')
    require(len(result['devices']) == 2, 'Missing campaign device')
    for slot, row in enumerate(result['devices']):
        name = spec.jobs[slot]
        final = jobs[name][-1]
        archive = _regular(path/(name+'.tar.gz'))
        games = row['totals']['games'] if spec.run in (
            space.ANCHOR, space.CONTEXT, space.PLACEMENT, space.AGE, space.LAG, space.STITCH,
            space.SEQUENCE, space.CADENCE, space.UNROLL, space.OUTLOOK) else row['games']
        if spec.run in (space.ANCHOR, space.CONTEXT, space.PLACEMENT, space.CACHE, space.SWEEP, space.AGE,
                        space.SUSTAIN, space.LAG, space.GROW, space.REACH, space.STITCH, space.ASCENT,
                        space.SEQUENCE, space.CADENCE, space.UNROLL, space.SUMMIT, space.OUTLOOK, space.TRAVERSE):
            require({k: v['games'] for k, v in row['training'].items()} ==
                    {lane: spec.updates//2*432 for lane in ('lane0', 'lane1')},
                    'Incomplete matched replay lanes')
        with archive.open('rb') as f:
            require(row['slot'] == slot and row['job'] == name and games == spec.updates*432
                    and row['archive'] == final.digest and archive.stat().st_size == final.size
                    and file_digest(f, 'sha256').hexdigest() == final.digest, 'Wrong campaign archive')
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


def _inventory(store, jobs, spec, *, retained=False):
    rows = {}
    for name in spec.jobs:
        archive = QueueArchive(store, name, spec.reader.plan.LAUNCH)
        expected = {}
        final = spec.terminal(name)
        for step in ((final,) if retained else (*spec.older(name), final)):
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


def _review(store, path, report_sha, spec):
    jobs, evidence = _local(path, report_sha, spec)
    rows = _inventory(store, jobs, spec)
    doc = dict(bucket=BUCKET, run=spec.run, attempt=path.name, launch=spec.reader.plan.LAUNCH,
               evidence=evidence, objects=rows)
    old = [r for r in rows.values() if r['step'] in spec.older(r['job'])]
    require(len(rows) == 12 and len(old) == 8, 'Wrong retirement set')
    return jobs, dict(doc, sha256=_hash(_encode(doc)), retire_bytes=sum(r['size'] for r in old))


def preview(store, attempt, report_sha):
    """Read all identities without requesting an object change."""
    with _locked(store, attempt, report_sha) as (path, _, spec):
        return _review(store, path, report_sha, spec)[1]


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
    with _locked(store, attempt, report_sha) as (path, guard, spec):
        jobs, review = _review(store, path, report_sha, spec)
        require(review['sha256'] == reviewed_sha, 'Changed preview')
        rows = review['objects']
        keep = {k: v for k, v in rows.items() if v['step'] == spec.terminal(v['job'])}
        removed = []
        # Verify all four payload absences before deleting any publication marker.
        for kind in ('payload', 'marker'):
            for key, row in keep.items():
                require(_head(store, key).items() <= row.items(), 'Changed protected recovery point')
            for key, row in sorted(rows.items()):
                if row['kind'] != kind or row['step'] not in spec.older(row['job']):
                    continue
                guard()
                head = _head(store, key)
                require(head.items() <= row.items(), 'Changed retirement target')
                response = store.client.delete_object(Bucket=BUCKET, Key=key, IfMatch=row['etag'])
                require(response['ResponseMetadata']['HTTPStatusCode'] == 204, 'Unconfirmed conditional delete')
                removed.append(key)
            for key in removed:
                _absent(store, key)
        require(len(removed) == 8 and len(keep) == 4 and _inventory(store, jobs, spec, retained=True) == keep,
                'Changed terminal objects after retirement')
        return dict(preview=reviewed_sha, retired=removed, bytes=review['retire_bytes'], retained=keep)
