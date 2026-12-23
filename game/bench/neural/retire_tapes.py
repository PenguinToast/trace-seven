"""Retire worker copies of audited training tapes after a sparse dual study closes.

The trusted caller supplies the absolute original attempt and verified report,
excludes reattachment, authenticates the SSH host and checks live ownership,
devices, watchdog, lease and budget in guard(). Preview first. Save the returned
mapping and pass it back as preview=... to apply. Never resume the old workspace.
"""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import re
from threading import Lock

import async_snapshot
from dual_report import digest, require
import heads_replicates as heads
import retire_inputs
import retire_rounds
from retire_sequence import _file, drained, jobs_for
import window_archive


SUFFIXES = ('.json', '.choices.json', '.audit.json')
CIRCUIT_REPAIRS = ('.provisional.json', '.disputed.json', '.disputes.json')
BATCH = 24

# The frozen circuit verifier temporarily installs a study-specific
# shared_epoch.verify in this interpreter. Even different job folders
# must take turns during that check. Network checks remain independent.
_report_lock = Lock()


def _verified_report(reader, folder):
    with _report_lock:
        return json.loads(json.dumps(reader.report(folder), allow_nan=False))


def _stamp(path):
    require(path.resolve(strict=True) == path and path.is_file(), 'Unsafe terminal archive')
    st = path.stat()
    return st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns, st.st_ctime_ns


def _training_reader(root):
    # Closed four-lane successors share the E851 sparse format. Resolve
    # the reader from the study, then check both the exact job and root.
    if root == 'cloud-credit-e991':
        import credit_results as reader
        return reader, 'credit.verified.json'
    if root == 'cloud-cache-e1027':
        import cache_results as reader
        return reader, 'cache.verified.json'
    if root == 'cloud-grow-e1201':
        import grow_results as reader
        return reader, 'grow.verified.json'
    if root in ('cloud-forkfirst-e1367', 'cloud-forksecond-e1367'):
        import fork_plan
        wave = fork_plan.ROOTS.index(root)
        return fork_plan.readers(wave), fork_plan.GROUPS[wave]+'.verified.json'
    if root == 'cloud-line-e1534':
        import line_results as reader
        return reader, 'line.verified.json'
    if root == 'cloud-voyage-e1505':
        import voyage_results as reader
        return reader, 'voyage.verified.json'
    if root == 'cloud-traverse-e1343':
        import traverse_results as reader
        return reader, 'traverse.verified.json'
    if root == 'cloud-summit-e1293':
        import summit_results as reader
        return reader, 'summit.verified.json'
    if root == 'cloud-ascent-e1268':
        import ascent_results as reader
        return reader, 'ascent.verified.json'
    if root == 'cloud-reach-e1239':
        import reach_results as reader
        return reader, 'reach.verified.json'
    if root == 'cloud-sustain-e1148':
        import sustain_results as reader
        return reader, 'sustain.verified.json'
    if root == 'cloud-sweep-e1100':
        import sweep_results as reader
        return reader, 'sweep.verified.json'
    if root == 'cloud-circuit-e851':
        import circuit_results as reader
        return reader, 'circuit.verified.json'
    if root == 'cloud-stride-e900':
        import stride_results as reader
        return reader, 'stride.verified.json'
    if root == 'cloud-relay-e859':
        import relay_results as reader
        return reader, 'relay.verified.json'
    return None


def _protocol(root, launch):
    # The long studies retain different weights from the 40-round
    # retirement path. Only the post-close tape inventory is common.
    training = _training_reader(root)
    if training:
        reader, _ = training
        require(re.fullmatch('[a-f0-9]{64}', launch or ''), 'Unsealed training launch')
    elif root == 'cloud-range-e712':
        import range_results as reader
    elif root == 'cloud-span-e542':
        import span_results as reader
    else:
        reader = retire_rounds.window_reader(root)
    spec = reader.protocol()
    require(spec.root == root and spec.launch == launch and spec.rounds in (40, 240),
            'Unknown launch or sparse study')
    return spec


def _archive(path, job, sha, device, rounds):
    """Derive paths from fixed indices, never from an archive member or marker key."""
    training = _training_reader(path.parent.parent.name) if isinstance(path, Path) else None
    if training:
        plan = training[0].plan
        require(rounds == plan.ROUNDS and job in plan.jobs() and isinstance(path, Path)
                and path.parent.parent.name == plan.TARGET.name, 'Unexpected training deployment')
    if rounds == 240:
        from cloud_queue import window_validator
        require(training or job['name'] in heads.SUSTAINED_JOBS, 'Unknown sustained job')
        window = window_validator(job)
    else:
        window = window_archive
    root = window._scope(job, rounds)
    require(rounds in (40, 240) and job['args'][3] == str(rounds) and device['job'] == job['name']
            and device['archive'] == sha and path.resolve(strict=True) == path.absolute(),
            'Wrong sparse archive or verified result')
    cache = {}
    files, hashes = heads.read_archive(path, job, sha, cache_hashes=cache, extended=True, curve=True)
    markers = {k.removesuffix('.ready.json'): v for k, v in files.items() if window_archive._receipt(k)}
    # Use the sparse validator on the same bounded read. It checks every marker
    # against physical file digests, optimizer commitments and the job identity.
    physical = {k: v for k, v in hashes.items() if k != 'window.json' and not window_archive._receipt(k)}
    physical.update({root+'-controls/'+k: v for k, v in cache.items()})
    if training:
        # Relay validates its own job scope above, then delegates both
        # independent parent checks to the same E851 window implementation.
        import circuit_window
        pair = plan.course(path.parent.parent).parents[job['name']]
        lanes = ('lane0', 'lane1')
        origins = tuple(pair[k]['checkpoint'] for k in lanes)
        manifest = circuit_window._record(job, True, rounds, plan.MID, physical, markers, parents=origins)
        # E851's training-only report binds omitted weights through the
        # complete manifest digest and reports both surviving pairs directly.
        require(not cache and tuple(device['training'][k]['parent'] for k in lanes) == origins
                and all(device[key] == {k: hashes[f'{k}/{n-1:04d}.pt'] for k in lanes}
                        for key, n in (('midpoints', plan.MID), ('endpoints', rounds))),
                'Changed retained training weights')
    else:
        manifest = window._record(job, True, rounds, 120 if rounds == 240 else 16, physical, markers)
        require(device['window']['omitted_commitments'] == manifest['omitted']
                and device['window']['measured'] == {k: v for k, v in hashes.items() if k.endswith('.pt')},
                'Changed terminal commitments')
    require(files['window.json'] == window.encode(manifest)
            and device['window']['manifest'] == hashes['window.json'],
            'Changed terminal commitments')
    rows = []
    for i in range(rounds):
        targets, protected, size = {}, {}, 0
        for lane in ('lane0', 'lane1'):
            stem = f'{lane}/{i:04d}'
            protected[root+'/'+stem+'.ready.json'] = manifest['markers'][stem]
            if training and training[1] in ('forkfirst.verified.json', 'forksecond.verified.json') and i == 0:
                # Each planning output also contains its own copy of the
                # workload. The terminal archive and marker bind this copy.
                # Keep the staging inputs and the four scored weights intact.
                key = lane+'-workload.json'
                targets[root+'/'+key] = hashes[key]
                size += len(files[key])
            # _record has bound these optional files to the protected marker.
            repairs = tuple(k for k in CIRCUIT_REPAIRS if stem+k in hashes) if training else ()
            for suffix in SUFFIXES + repairs:
                key = stem+suffix
                require(files[key], 'Empty archived tape')
                targets[root+'/'+key] = hashes[key]
                size += len(files[key])
        rows.append((targets, protected, size))
    return rows


def _batches(evidence, rounds):
    for start in range(0, rounds, BATCH):
        targets, protected, sizes = {}, {}, {}
        for slot in ('0', '1'):
            rows = evidence[slot][start:start+BATCH]
            targets[slot] = {k: v for t, _, _ in rows for k, v in t.items()}
            protected[slot] = {k: v for _, p, _ in rows for k, v in p.items()}
            sizes[slot] = sum(n for _, _, n in rows)
        yield targets, protected, sizes


def _retire(ssh, launch, names, batches, proof, guard, preview):
    def dispatch(targets, protected, pin=None):
        payload = [launch, names, targets, None, False, pin]
        if protected:
            payload.append(protected)
        command = retire_inputs._command(payload)
        guard()
        result = retire_inputs._execute(ssh, command, launch, False, pin)
        slots = result['slots']
        require(set(slots) == set(targets) and result['total_bytes'] == sum(s['bytes'] for s in slots.values())
                and all(s['files'] + s['missing'] == len(targets[k]) for k, s in slots.items()),
                'Unexpected inventory')
        return result

    # Only strict mode can authorize removal. It binds every live marker and
    # the terminal exit files to the token and rechecks them during unlink.
    rows, count, size = [], 0, 0
    for targets, protected, sizes in batches:
        result = dispatch(targets, protected)
        require(all(result['slots'][k] == dict(files=len(targets[k]), missing=0, bytes=n)
                    for k, n in sizes.items()), 'Missing or inconsistent worker tapes')
        rows.append(result)
        count += sum(len(v) for v in targets.values())
        size += result['total_bytes']
    current = dict(launch=launch, proof=proof, batches=rows, files=count, total_bytes=size, committed=False)
    if preview is None:
        return current
    require(current == preview and size > 0, 'Stale tape preview')
    for (targets, protected, _), row in zip(batches, rows, strict=True):
        result = dispatch(targets, protected, row['token'])
        require(result == dict(row, committed=True), 'Changed tape retirement')
        after = dispatch(targets, None)
        require(after['total_bytes'] == 0 and all(v['files'] == 0 for v in after['slots'].values()),
                'Retirement readback failed')
    return dict(current, committed=True)


def _report_location(folder, report):
    # The first five sparse campaigns published one verified report next
    # to their attempt. Keep checking both archives against that original.
    if report.parent == folder:
        return bool(re.fullmatch('[a-z0-9-]+[.]verified[.]json', report.name))
    legacy = {'cloud-window-e449': 'window', 'cloud-tail-e455': 'tail', 'cloud-mix-e465': 'mix',
              'cloud-warm-e475': 'warm', 'cloud-soft-e484': 'soft'}
    label = legacy.get(folder.parent.name)
    return (label is not None and report == folder.parent/(label+'.verified.json')
            and not os.path.lexists(folder/report.name))


def retire(ssh, folder, launch, store, *, devices, guard, report, preview=None):
    """Preview or verify and apply a whole closed two-device study."""
    guard()
    root, outbox = folder.parent, folder/'outbox'
    require(folder.resolve(strict=True) == folder and root.parent == Path('.neural').resolve()
            and store.run == root.name and store.lane == 'scratch'
            and re.fullmatch('attempt-[0-9a-f]{32}', folder.name) and not os.path.lexists(folder/'sequence.json')
            and _report_location(folder, report)
            and len(devices) == len(set(devices)) == 2, 'Expected a standalone Scratch study')
    spec = _protocol(root.name, launch)
    with ExitStack() as locks:
        for directory in (folder, outbox):
            _file(directory/'uploads.lock')
            locks.enter_context(async_snapshot._claim(directory))
        paths = (report, folder/'deployed.json', folder/'selection.json', outbox/'uploads.json')
        proof = {p.name: digest(_file(p)) for p in paths}
        deploy, selection = (json.loads(_file(p)) for p in paths[1:3])
        require(deploy == dict(attempt=folder.name, key=launch, devices=devices)
                and selection['attempt'] == folder.name and selection['project'] == root.name
                and selection['plan'] == launch and _file(folder/'load.jsonl'), 'Unexpected deployment')
        terminal = heads.receipts(folder/'campaign.log', folder, study=spec)
        groups = jobs_for(root, launch, folder, store)
        require([len(g) for g in groups] == [1, 1], 'Expected a dedicated job on each device')
        jobs = {(launch, j.name): j for j, in groups}
        drained(_file(outbox/'uploads.json'), jobs, {(launch, k): v for k, v in terminal.items()})
        evidence, names, stamps = {}, [], {}
        result = json.loads(_file(report))
        training = _training_reader(root.name)
        if training:
            reader, filename = training
            # This checks the independent referee's repair evidence as well
            # as the original two-pass learner receipts. No game is replayed.
            require(report == folder/filename
                    and result == _verified_report(reader, folder),
                    'Changed terminal training report')
            guard()
        verified = result['devices']
        for slot, ((job,), device) in enumerate(zip(groups, verified, strict=True)):
            require(device['slot'] == job.slot == slot and job.name == list(spec.seeds)[slot],
                    'Wrong job placement')
            path = folder/(job.name+'.tar.gz')
            stamps[path] = _stamp(path)
            sha = terminal[job.name]
            retire_rounds._verified(job.archive, path, sha)
            evidence[str(slot)] = _archive(path, job.spec, sha, device, spec.rounds)
            names.append([job.name])

        def check():
            guard()
            require(all(digest(_file(p)) == proof[p.name] for p in paths)
                    and all(_stamp(p) == stamp for p, stamp in stamps.items()), 'Changed retirement evidence')

        return _retire(ssh, launch, names, list(_batches(evidence, spec.rounds)), proof, check, preview)
