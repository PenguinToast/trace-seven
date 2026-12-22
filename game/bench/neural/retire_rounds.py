"""Retire disposable numbered worker checkpoints of a drained dual study.

Caller authenticates the SSH connection, checks the original devices and
excludes reattachment. Both R2 and the local terminal archive must survive.
Keep the worker endpoints, midpoints, optimizer receipts, logs and inputs.
E449/E455 sparse archives omit superseded weights. Retiring these originals
is irreversible. Require every original on the worker, even on a new preview.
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
    require('--window-curve' not in job['args']
            and root == '.neural/'+job['name'] and re.fullmatch(r'\.neural/[a-z][a-z0-9-]+', root)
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


def _verified(archive, path, expected, *, window_item=None):
    records = archive._records()
    require(records, 'Missing terminal R2 receipt')
    latest = records[-1]
    require(path.resolve(strict=True) == path.absolute() and path.is_file()
            and latest['complete'] and latest['sha256'] == expected and latest['size'] == path.stat().st_size,
            'Expected matching local and terminal R2 archives')
    # These ETags are change detectors for objects previously verified by
    # full readback. A changed or absent ETag blocks automatic retirement.
    head = archive.client.head_object(Bucket=archive.bucket, Key=archive._payload(latest))
    require(latest['etag'] and head.get('ETag') == latest['etag']
            and head.get('ContentLength') == latest['size'], 'Changed R2 payload')
    if window_item is not None:
        require(window_item['metadata']['count'] == 80 and window_item['step'] == latest['step']
                and window_item['size'] == latest['size'] and d.digest(path) == expected
                and archive._read(latest) == latest['etag'], 'Changed terminal window readback')


def _window_targets(path, job, device):
    """Bind each original digest to a verified marker. Only explicitly unscored
    weights can be targets. Update 20 is also protected on the worker.
    """
    import window_archive
    from dual_report import digest

    manifest = window_archive.validate(path, job, terminal=True)
    verified = device['window']
    measured = verified['measured']
    omitted = manifest['omitted']
    require(device['job'] == job['name'] and verified['manifest'] == digest(window_archive.encode(manifest))
            and verified['omitted_commitments'] == omitted and measured['scratch.pt'] == manifest['initial'],
            'Changed verified window')
    root = job['outputs'][0]+'/'
    targets, protected = {}, {root+'scratch.pt': measured['scratch.pt']}
    for lane in ('lane0', 'lane1'):
        for n in range(1, 41):
            stem = f'{lane}/{n-1:04d}'
            protected[root+stem+'.ready.json'] = manifest['markers'][stem]
            weight = stem+'.pt'
            if n in (16, 40):
                protected[root+weight] = measured[weight]
            elif n == 20:
                protected[root+weight] = omitted[weight]
            else:
                targets[root+weight] = omitted[weight]
    return targets, protected


def window_reader(root):
    """Only these pinned protocols support omission of unscored weights."""
    import tail_results
    import window_results
    import mix_results
    import soft_results
    import warm_results

    if root in ('cloud-peer-ab-e541', 'cloud-peer-cd-e541'):
        from functools import partial
        from types import SimpleNamespace
        import peer_results
        return SimpleNamespace(protocol=partial(peer_results.protocol, peer_results.PEER_GROUPS[root]),
                               report=peer_results.report)
    if root == 'cloud-trace-e513':
        import trace_results
        return trace_results
    if root == 'cloud-order-e521':
        import order_results
        return order_results
    if root == 'cloud-switch-e546':
        import switch_results
        return switch_results
    if root == 'cloud-group-e549':
        import group_results
        return group_results
    if root == 'cloud-route-e1174':
        import route_results
        return route_results
    if root == 'cloud-lag-e1165':
        import lag_results
        return lag_results
    if root == 'cloud-cadence-e1304':
        import cadence_results
        return cadence_results
    if root == 'cloud-outlook-e1351':
        import outlook_results
        return outlook_results
    if root == 'cloud-unroll-e1278':
        import unroll_results
        return unroll_results
    if root == 'cloud-sequence-e1276':
        import sequence_results
        return sequence_results
    if root == 'cloud-stitch-e1259':
        import stitch_results
        return stitch_results
    if root == 'cloud-age-e1115':
        import age_results
        return age_results
    if root == 'cloud-placement-e1056':
        import placement_results
        return placement_results
    if root == 'cloud-context-e1047':
        import context_results
        return context_results
    if root == 'cloud-anchor-e1010':
        import anchor_results
        return anchor_results
    if root == 'cloud-tempo-e983':
        import tempo_results
        return tempo_results
    if root == 'cloud-forecast-e907':
        import forecast_results
        return forecast_results
    if root == 'cloud-frontier-e849':
        import frontier_results
        return frontier_results
    if root == 'cloud-stream-e844':
        import stream_curve_results
        return stream_curve_results
    if root == 'cloud-late-e834':
        import late_results
        return late_results
    if root == 'cloud-interaction-e815':
        import interaction_results
        return interaction_results
    if root == 'cloud-cost-e803':
        import menu_cost_results
        return menu_cost_results
    if root == 'cloud-balance-e786':
        import balance_results
        return balance_results
    if root == 'cloud-mechanics-e770':
        import mechanics_results
        return mechanics_results
    if root == 'cloud-shared-e763':
        from functools import partial
        from types import SimpleNamespace
        import shared_retry_plan
        import shared_results
        return SimpleNamespace(protocol=partial(shared_results.protocol, study=shared_retry_plan, root=root),
                               report=shared_results.report)
    if root == 'cloud-shared-e721':
        import shared_results
        return shared_results
    if root == 'cloud-tiling-e599':
        import tiling_results
        return tiling_results
    if root == 'cloud-baseline-e565':
        import baseline_results
        return baseline_results
    if root == 'cloud-phase-e556':
        import phase_weight_results
        return phase_weight_results
    if root == 'cloud-pairing-e494':
        import pairing_results
        return pairing_results
    reader = {'cloud-window-e449': window_results, 'cloud-tail-e455': tail_results,
              'cloud-mix-e465': mix_results, 'cloud-warm-e475': warm_results,
              'cloud-soft-e484': soft_results}.get(root)
    require(reader is not None, 'Unknown sparse retirement protocol')
    return reader


def _retire_window(ssh, attempt, spec, store, groups, commit):
    """Require the full independent study reader on both preview and commit."""
    import async_snapshot
    import retire_sequence
    reader = window_reader(spec.root)
    require(spec == reader.protocol(), 'Unknown sparse retirement protocol')
    outbox = attempt/'outbox'
    journal = outbox/'uploads.json'
    for folder in (attempt, outbox):
        lock = folder/'uploads.lock'
        require(lock.is_file() and lock.resolve() == lock.absolute(), 'Missing or unsafe upload lock')
    with async_snapshot._claim(attempt), async_snapshot._claim(outbox):
        deployment = json.loads(retire_sequence._file(attempt/'deployed.json'))
        require(deployment['key'] == spec.launch and deployment['attempt'] == attempt.name
                and len(deployment['devices']) == len(set(deployment['devices'])) == 2
                and retire_sequence._file(attempt/'load.jsonl'), 'Incomplete sparse deployment')
        lanes = retire_sequence.jobs_for(attempt.parent, spec.launch, attempt, store)
        require([[(j.index, j.spec) for j in group] for group in lanes] == groups,
                'Changed sparse job assignment')
        jobs = {(j.key, j.name): j for j, in lanes}
        terminal = receipts(attempt/'campaign.log', attempt, study=spec)
        raw = retire_sequence._file(journal)
        retire_sequence.drained(raw, jobs, {(spec.launch, k): v for k, v in terminal.items()})
        items = {r['item']['job']: r['item'] for r in json.loads(raw)['rows'] if r['item']['terminal']}
        devices = reader.report(attempt)['devices']
        targets, protected, names = {}, {}, []
        for (j,), device in zip(lanes, devices, strict=True):
            path = attempt/(j.name+'.tar.gz')
            require(device['slot'] == j.slot and device['archive'] == terminal[j.name],
                    'Changed independent verification')
            _verified(j.archive, path, terminal[j.name], window_item=items[j.name])
            targets[str(j.slot)], protected[str(j.slot)] = _window_targets(path, j.spec, device)
            names.append([j.name])
        require(retire_sequence._file(journal) == raw, 'Changed sparse journal')
        command = retire_inputs._command([spec.launch, names, targets, None, False, commit, protected])
        return retire_inputs._execute(ssh, command, spec.launch, False, commit)


def handoff(ssh, attempt, spec, store, devices, guard, *, minimum_bytes=0):
    """After exclusive successor claim, reclaim a closed 2×80 window before staging.

    Both calls to retire revalidate the locked local and R2 archives. Check
    the lease again at dispatch, after those potentially long readbacks.
    Require manual review of an interrupted commit, even on a fresh claim.
    """
    import os
    require(spec == window_reader(attempt.parent.name).protocol(), 'Wrong handoff protocol')
    intent = attempt/'retire-window.intent.json'
    done = attempt/'retire-window.done.json'
    expected = dict(key=spec.launch, devices=devices, attempt=attempt.name)

    def record(path, row):
        with path.open('x', encoding='utf8') as out:
            json.dump(row, out, allow_nan=False)
            out.flush()
            os.fsync(out.fileno())

    def check():
        guard()
        path = attempt/'deployed.json'
        require(len(devices) == len(set(devices)) == 2 and path.resolve(strict=True) == path
                and json.loads(path.read_bytes()) == expected, 'Previous worker does not match')
        require(not any(os.path.lexists(p) for p in (intent, done)), 'Inspect previous retirement')

    class Dispatch:
        def __init__(self, preview=None):
            self.preview = preview
            self.checked = False

        def get_transport(self):
            if not self.checked:
                check()
                if self.preview is not None:
                    record(intent, self.preview)
                self.checked = True
            return ssh.get_transport()

    check()
    preview = retire(Dispatch(), attempt, spec, store)
    require(preview['launch'] == spec.launch and preview['seed'] is False and preview['committed'] is False
            and set(preview['slots']) == {'0', '1'}
            and all(s['files'] == 74 and s['missing'] == 0 and 74*29_000_000 < s['bytes'] < 74*33_000_000
                    for s in preview['slots'].values())
            and preview['total_bytes'] == sum(s['bytes'] for s in preview['slots'].values()),
            'Unexpected intermediate weight set')
    require(type(minimum_bytes) is int and 0 <= minimum_bytes <= preview['total_bytes'],
            'Insufficient eligible intermediate weights')
    check()
    result = retire(Dispatch(preview), attempt, spec, store, commit=preview['token'])
    require(intent.is_file() and result == dict(preview, committed=True), 'Retirement differs from preview')
    record(done, result)
    return result['total_bytes']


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
    if spec.root in ('cloud-window-e449', 'cloud-tail-e455', 'cloud-mix-e465', 'cloud-warm-e475',
                      'cloud-soft-e484', 'cloud-pairing-e494', 'cloud-trace-e513', 'cloud-order-e521') or any(
            '--window-curve' in job['args'] for (_, job), in groups):
        return _retire_window(ssh, attempt, spec, store, groups, commit)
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
