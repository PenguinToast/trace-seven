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


def linear_inputs(receipt, token, devices, chain):
    """Bind closed, individually claimed attempts to one already deployed successor.

    Caller supplies oldest first, including the active attempt last. No discovery,
    skipped links, --then campaigns or retiring a workspace needed for reattachment.
    Stage deltas read only a shared inputs.tar.gz from the four preceding plans.
    """
    require(len(chain) >= 2 and len({p.parent for p, _ in chain}) == len(chain)
            and len({key for _, key in chain}) == len(chain)
            and Path(token['claimed']) == chain[-1][0]/'claimed.json', 'Wrong active successor')
    lease = sha256(_file(receipt)).hexdigest()
    prior = None
    for folder, key in chain:
        require(folder.parent.parent == receipt.parent.parent.parent
                and not (folder/'sequence.json').exists() and not (folder/'sequence.json').is_symlink(),
                'Expected an individual project attempt')
        raw = _file(folder/'selection.json')
        selection = json.loads(raw)
        previous = selection.pop('after', None)
        require(selection == dict(project=folder.parent.name, attempt=folder.name, plan=key, lease=lease)
                and (prior is None or previous == prior), 'Changed predecessor or selection')
        require(json.loads(_file(folder/'deployed.json')) ==
                dict(key=key, devices=devices, attempt=folder.name), 'Changed deployment')
        prior = dict(selection, sha256=sha256(raw).hexdigest())
    return [(folder, key, len(chain)-1-i > 4) for i, (folder, key) in enumerate(chain[:-1])]


def closed_inputs(ssh, folder, launch, store, *, seed, guard, preview=None):
    """Retire only the requested verified duplicates. The caller saves the preview."""
    guard()
    with ExitStack() as locks:
        outbox = folder/'outbox'
        for root in (folder, outbox):
            _file(root/'uploads.lock')
            locks.enter_context(snapshot._claim(root))
        require(_file(folder/'load.jsonl'), 'Missing completed monitor')
        journal = _file(outbox/'uploads.json')
        groups = jobs_for(folder.parent, launch, folder, store)
        require([len(g) for g in groups] == [1, 1], 'Expected two dedicated lanes')
        jobs = {(launch, job.name): job for job, in groups}
        completed = [line.split() for line in _file(folder/'campaign.log').decode().splitlines()
                     if ' completed ' in line]
        require(len(jobs) == len(completed) == 2 and all(len(row) == 6 and row[1] == 'completed'
                for row in completed), 'Expected two terminal receipts')
        terminal = {(launch, row[0]): row[4] for row in completed}
        drained(journal, jobs, terminal)
        for key, job in jobs.items():
            path = folder/(job.name+'.tar.gz')
            require(path.resolve(strict=True) == path.absolute() and d.digest(path) == terminal[key],
                    'Changed terminal archive')
            _verified(job.archive, path, terminal[key])

        def dispatch(pin=None):
            command = retire_inputs.make(folder.parent, launch, seed=seed, commit=pin)
            guard()
            require(_file(outbox/'uploads.json') == journal, 'Backup journal changed')
            return retire_inputs._execute(ssh, command, launch, seed, pin)

        current = dispatch()
        if preview is None:
            return current
        require(preview == current and current['total_bytes'] > 0, 'Changed or empty input preview')
        result = dispatch(current['token'])
        require(result == dict(current, committed=True) and dispatch()['total_bytes'] == 0,
                'Incomplete input retirement')
        return result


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
