"""Retire intermediate weights or duplicate lane inputs after a supervised --then handoff.

Trusted operator only. Supply the exact original sequence and predecessor,
a deployed single-plan successor, and independent local reports. Authenticate
the SSH host and enforce the project budget and watchdog in guard(). Keep all
old attempt locks across preview and recheck. Never start an upload queue.
"""
from contextlib import ExitStack
from hashlib import sha256
import json
from pathlib import Path

import async_snapshot as snapshot
import dual_queue as d
from dual_report import require
import retire_inputs
from retire_rounds import _copies, _curve, _verified, read_archive, receipts
import stream_follow as follow
from stream_queue import jobs_for


def drained(data, jobs, terminal):
    """Require exactly one terminal receipt per pinned plan/job in the shared outbox."""
    journal = json.loads(data)
    rows = journal['rows']
    require(journal['version'] == 1 and type(rows) is list and set(jobs) == set(terminal)
            and sha256(snapshot._encode(rows)).hexdigest() == journal['sha256'], 'Invalid shared journal')
    previous, finished = {}, {}
    for row in rows:
        item = snapshot.Item(**row['item'])
        key = item.plan, item.job
        require(key in jobs and key not in finished and item.step > previous.get(key, 0)
                and row['record'] == dict(complete=item.terminal, step=item.step, sha256=item.digest),
                'Unverified, unordered or extra snapshot')
        jobs[key].check(item)
        previous[key] = item.step
        if item.terminal:
            finished[key] = item.digest
    require(finished == terminal, 'Incomplete or different terminal archives')


def _file(path):
    require(path.resolve(strict=True) == path.absolute() and path.is_file(), 'Expected a regular local file')
    return path.read_bytes()


def _plan_jobs(entries):
    jobs, terminal = {}, {}
    for folder, spec, store, report in entries:
        lanes = jobs_for(folder.parent, spec.launch, folder, store)
        require(folder.parent.name == spec.root and [len(lane) for lane in lanes] == [1, 1],
                'Expected a dedicated dual deployment')
        hashes = receipts(folder/'campaign.log', folder, study=spec)
        rows = json.loads(_file(report))['repeats']
        require(len(rows) == 2 and {r['name']: r['archive'] for r in rows} == hashes,
                'Missing independent verification')
        for job, in lanes:
            key = job.key, job.name
            require(key not in jobs, 'Duplicate terminal job')
            jobs[key], terminal[key] = job, hashes[job.name]
    return jobs, terminal


def _verified_targets(entries, journal):
    jobs, terminal = _plan_jobs(entries)
    drained(journal, jobs, terminal)
    targets = {}
    for folder, spec, _, _ in entries:
        lanes, copies = [], {}
        for job in sorted((j for j in jobs.values() if j.key == spec.launch), key=lambda j: j.slot):
            path = folder/(job.name+'.tar.gz')
            sha = terminal[job.key, job.name]
            _verified(job.archive, path, sha)
            files, hashes = read_archive(path, job.spec, sha, extended=True, curve=_curve(job.spec))
            copies[str(job.slot)] = _copies(files, hashes, spec, job.spec)
            lanes.append([job.name])
            del files, hashes
        require(set(copies) == {'0', '1'} and all(copies.values()), 'Missing checkpoint scope')
        targets[spec.launch] = lanes, copies
    return targets


def retire(ssh, receipt, token, previous, entries, successor, devices, guard, *, commit=None, inputs_only=False):
    """Return previews or apply their exact tokens. Caller decides which totals are expected."""
    require(type(inputs_only) is bool, 'Choose one retirement scope')
    head, spec, _, _ = entries[0]
    nxt, key = successor
    order = follow.sequence(head, spec.launch, previous, [(f, s.launch) for f, s, _, _ in entries[1:]])
    require(len(order) > 1 and nxt.parent not in {p.parent for p, _, _ in order}
            and key not in {k for _, k, _ in order} and Path(token['claimed']) == nxt/'claimed.json',
            'Require a distinct successor after the chained jobs')
    instance = json.loads(_file(receipt))['id']
    outbox = head/'outbox'

    def check():
        guard()
        d.lease.check_stream(receipt, token)
        follow.pin_sequence(order, receipt, instance, write=False)
        campaign = follow.pin_sequence(follow.sequence(nxt, key, head, []), receipt, instance, write=False)
        require(campaign == token['campaign'], 'Wrong successor stream')
        for folder, launch, _ in [*order, (nxt, key, head)]:
            require(json.loads(_file(folder/'deployed.json')) ==
                    dict(key=launch, devices=devices, attempt=folder.name), 'Deployment changed')
            if folder != nxt:
                require(_file(folder/'load.jsonl'), 'Missing completed monitor')

    check()
    with ExitStack() as locks:
        for folder in [*(p for p, _, _ in order), outbox]:
            path = folder/'uploads.lock'
            require(path.resolve(strict=True) == path.absolute() and path.is_file(), 'Invalid upload lock')
            locks.enter_context(snapshot._claim(folder))
        journal = _file(outbox/'uploads.json')
        targets = _verified_targets(entries, journal)
        require(commit is None or set(commit) == set(targets) and all(
            isinstance(s, str) and len(s) == 64 and all(c in '0123456789abcdef' for c in s)
            for s in commit.values()), 'Invalid sequence preview')
        results = {}
        for launch, (lanes, copies) in targets.items():
            check()
            require(_file(outbox/'uploads.json') == journal, 'Backup journal changed')
            pin = None if commit is None else commit[launch]
            if inputs_only:
                # Use the two lane copies only. The shared delta base remains
                # available even if deployment of a later successor fails.
                folder = next(t for t, s, _, _ in entries if s.launch == launch)
                cmd = retire_inputs.make(folder.parent, launch, seed=False, commit=pin)
                check()
                require(_file(outbox/'uploads.json') == journal, 'Backup journal changed')
            else:
                cmd = retire_inputs._command([launch, lanes, copies, None, False, pin])
            results[launch] = retire_inputs._execute(ssh, cmd, launch, False, pin)
        return results
