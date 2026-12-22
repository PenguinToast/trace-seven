"""E1343. Release verified private worker copies between Summit and Traverse.

The caller holds the exclusive successor claim. Preserve all four shared
input archives, all worker outputs except sealed round tapes, and all local
and R2 evidence. Every transaction uses the existing strict, locked worker.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import tarfile

import after_unroll_space as prior
from closed_generations import BUCKET, _regular
import expired_inputs as owner
from expired_inputs import _read
import retire_inputs
import retire_tapes as tapes
from shared_space import _save
from span_window import _bind
from stitch_space import records
import stream_follow as follow
from stream_follow import check, d
import stream_space as space
import summit_plan as source
import summit_space as summit
from traverse_parents import ATTEMPT, SELECTION


BASES = (source, *prior.BASES[:3])
SHORT = {
    space.UNROLL: '8fc0dea492a94470cfbc2dffa2820b714c35377d2dc886ca35971077e3c6b494',
    space.CADENCE: 'a77b0d4fda88ec64b32129f838f3402c91877d9b6ac38b310162b30737f3cd51',
    space.SEQUENCE: 'f28bfab267a500a2c58da1e466c5331c19430dcf4749ed504d26fb2775571b6b',
    space.STITCH: '9d2c134b85c47dd5ada3ee2a678d93a3c21bccb9c9431c8f74fd547aa002d97d',
}
CHAIN = (space.SUMMIT, space.UNROLL, space.CADENCE, space.SEQUENCE, space.ASCENT,
         space.STITCH, space.REACH, space.MIXED, space.GROW)
RESERVE = ((space.SUSTAIN, space.SUSTAIN_ATTEMPT, space.SUSTAIN_SELECTION),
           (space.SWEEP, space.SWEEP_ATTEMPT, space.SWEEP_SELECTION))
STUDIES = (*[p for p in CHAIN if p != space.MIXED], *(p for p, _, _ in RESERVE))
MINIMUM = 9_000_000_000


def check_bases(bases):
    check(bases == [(p.TARGET.absolute(), p.LAUNCH) for p in BASES]
          and [p.name for p, _ in bases] == [space.SUMMIT, space.UNROLL, space.CADENCE, space.SEQUENCE],
          'Changed Traverse staging bases')


def previous_cleanup(after, devices):
    """Rebuild the completed Summit handoff at its original selection."""
    import after_unroll

    unroll = prior.summit.source
    old = unroll.TARGET.absolute()/after_unroll.ATTEMPT
    intent, done = (old/f'retire-window.{s}.json' for s in ('intent', 'done'))
    complete = after/'retired-unroll.json'
    paths = {*prior.previous_cleanup(old, devices), *records(unroll, old),
             old/'unroll.verified.json', old/'load.jsonl', after/'selection.json', after/'claimed.json',
             *(after.parent/name for name in summit.PACKAGE), intent, done}
    size = summit.validate(_read(intent), _read(done))
    files = {str(p): d.digest(_regular(p)) for p in sorted(paths)}
    check(files[str(old/'selection.json')] == after_unroll.SELECTION
          and _read(complete) == dict(launch=source.LAUNCH, devices=devices, bytes=size, files=files),
          'Changed Unroll retirement')
    return [*paths, complete]


def _history(after, devices):
    pin = dict(project=space.SUMMIT, attempt=ATTEMPT, sha256=SELECTION, plan=source.LAUNCH)
    lease = _read(after/'selection.json')['lease']
    reserve = {p: dict(project=p, attempt=a, sha256=s) for p, a, s in RESERVE}
    for project in (*CHAIN, *reserve):
        pin = reserve.get(project, pin)
        check(pin['project'] == project and re.fullmatch('attempt-[0-9a-f]{32}', pin['attempt']),
              'Unexpected Traverse predecessor')
        old = after.parent.parent/project/pin['attempt']
        selection = _read(old/'selection.json')
        launch = selection['plan']
        check(old.resolve(strict=True) == old and d.digest(_regular(old/'selection.json')) == pin['sha256']
              and selection['lease'] == lease and pin.get('plan', launch) == launch
              and selection['attempt'] == old.name and selection['project'] == project
              and d.digest(_regular(old/'claimed.json')) == space.shared_failed.PINS['claimed.json']
              and _read(old/'deployed.json') == dict(attempt=old.name, key=launch, devices=devices),
              'Changed closed campaign')
        if project != space.MIXED:
            yield old, launch, pin['sha256']
        pin = selection.get('after')


# These two long/short pairs still have the full per-slot input copies.
# Their shared delta seeds are stored separately and always excluded.
FULL_COPIES = (space.SUMMIT, space.UNROLL, space.TRAVERSE, space.OUTLOOK)


def _copies(project, names, files, ordinary):
    """Allow only original staging members. Refuse paths below the training roots."""
    label = project.split('-')[1]
    check(project in STUDIES and names == [[label+'-a'], [label+'-b']], 'Unexpected closed study')
    parents = {f'.neural/study/{job}/{p}.pt' for job, in names
               for p in (('parent',) if project in SHORT else ('parent', 'lane1'))}
    referee = {p for p in files if p.startswith('.neural/referee-source/')}
    check(len(referee) == (507 if project in SHORT else 508)
          and parents == {p for p in files if p.startswith('.neural/study/')}
          and not ordinary.keys() & (parents | referee) and ordinary.items() <= files.items(),
          'Changed private referee or parent inventory')
    targets = parents | referee
    # E1315 and earlier handoffs already retired the usual private copies.
    if project in FULL_COPIES:
        targets |= ordinary.keys()
    check(all(not set(p.split('/')) & {'', '.', '..'} and '\\' not in p
              and not any(p.startswith('.neural/'+job+'/') for job, in names)
              and not p.endswith('.ready.json') for p in targets), 'Unsafe input scope')
    return {p: files[p] for p in sorted(targets)}


def _private(root, launch, names, protected):
    lanes, ordinary, archive = retire_inputs._inputs(root, launch)
    check(lanes == names, 'Changed private worker assignment')
    targets = _copies(root.name, names, _read(root/'files.json'), ordinary)
    bundle = root/'inputs.tar.gz'
    # _inputs has checked the complete tar, content digests and launch.
    with tarfile.open(bundle, 'r:gz') as stream:
        sizes = {m.name: m.size for m in stream if m.isfile() and m.name in targets}
    if root.name in FULL_COPIES:
        targets[bundle.name] = archive
        sizes[bundle.name] = bundle.stat().st_size
    check(sizes.keys() == targets.keys(), 'Missing staged input')
    keys = list(targets)
    for start in range(0, len(keys), 300):
        group = {k: targets[k] for k in keys[start:start+300]}
        size = sum(sizes[k] for k in group)
        yield dict.fromkeys(('0', '1'), group), protected, dict.fromkeys(('0', '1'), size)


def _batches(root, launch, names, rounds, report):
    markers = {slot: dict(list(pins.items())[:2]) for slot, pins in rounds[0][1].items()}
    endpoints = {'0': {}, '1': {}}
    if root.name in (space.SUMMIT, space.TRAVERSE):
        for slot, (job,) in enumerate(names):
            device = report['devices'][slot]
            check(device['job'] == job and set(device['endpoints']) == {'lane0', 'lane1'},
                  'Changed Traverse endpoint source')
            endpoints[str(slot)] = {f'.neural/{job}/{k}/0239.pt': v for k, v in device['endpoints'].items()}
            markers[str(slot)].update(endpoints[str(slot)])
    yield from _private(root, launch, names, markers)
    if root.name in SHORT or root.name in (space.SUMMIT, space.TRAVERSE):
        for targets, protected, sizes in rounds:
            yield targets, {k: v | endpoints[k] for k, v in protected.items()}, sizes


def _transaction(ssh, launch, names, batch, proof, guard, stem):
    """Each group is restartable. A partial unlink requires inspection."""
    targets, _, sizes = batch
    pin = sha256(json.dumps(batch, sort_keys=True, separators=(',', ':')).encode()).hexdigest()
    proof = dict(proof, scope=pin)
    preview, done = (stem.with_suffix('.'+s+'.json') for s in ('preview', 'done'))
    guard()
    if not os.path.lexists(preview):
        check(not os.path.lexists(done), 'Worker receipt without inventory')
        row = tapes._retire(ssh, launch, names, [batch], proof, guard, None)
        _save(preview, row)
    row = _read(preview)
    inventory, = row['batches']
    slots = {k: dict(files=len(targets[k]), missing=0, bytes=n) for k, n in sizes.items()}
    check(row == dict(launch=launch, proof=proof, files=sum(len(t) for t in targets.values()),
                      total_bytes=sum(sizes.values()), batches=[inventory], committed=False)
          and re.fullmatch('[0-9a-f]{64}', inventory['token'])
          and inventory == dict(launch=launch, seed=False, token=inventory['token'], committed=False,
                                slots=slots, total_bytes=sum(sizes.values())),
          'Changed private retirement preview')
    if os.path.lexists(done):
        check(_read(done) == dict(row, committed=True), 'Changed private retirement receipt')
        # Do not issue another removal after a completed transaction.
        command = retire_inputs._command([launch, names, targets, None, False, None])
        guard()
        actual = retire_inputs._execute(ssh, command, launch, False, None)
        check(actual['total_bytes'] == 0 and actual['slots'] == {
            k: dict(files=0, bytes=0, missing=len(t)) for k, t in targets.items()},
            'Previously retired files returned')
    else:
        result = tapes._retire(ssh, launch, names, [batch], proof, guard, row)
        check(result == dict(row, committed=True), 'Changed private retirement result')
        _save(done, result)
        check(_read(done) == result, 'Incomplete private retirement receipt')
    return preview, done


def _study(ssh, old, launch, selection, store, devices, guard, evidence):
    root = old.parent
    label = root.name.split('-')[1]
    report = old/(label+'.verified.json')
    check(store.bucket == BUCKET and store.run == root.name and store.lane == 'scratch',
          'Wrong closed study archive')
    stamps = {p: tapes._stamp(_regular(p)) for p in
              [old/'claimed.json', *(root/n for n in ('inputs.tar.gz', 'jobs.json', 'files.json', 'lanes.json'))]}

    def dispatch(worker, key, names, rounds, proof, verify, preview):
        # Called under both study locks, only after verifying both terminal
        # R2 objects, deployments, optimizer chains and retained commitments.
        check(worker is ssh and key == launch and preview is None and proof['selection.json'] == selection
              and (root.name not in SHORT or proof[report.name] == SHORT[root.name]),
              'Changed verified worker scope')

        def stable():
            verify()
            check(all(tapes._stamp(p) == s for p, s in stamps.items()), 'Changed original package')

        receipts = []
        for index, batch in enumerate(_batches(root, launch, names, rounds, _read(report))):
            stem = evidence/f'{label}-{index:02d}'
            receipts.extend(_transaction(ssh, key, names, batch, proof, stable, stem))
        stable()
        return receipts

    retire = _bind(tapes.retire, _retire=dispatch)
    return retire(ssh, old, launch, store, devices=devices, guard=guard, report=report)


def _seeds(ssh, bases, guard):
    check_bases(bases)
    for root, key in bases:
        path = d.directory_for(key, 'inputs')
        sha = d.digest(_regular(root/'inputs.tar.gz'))
        guard()
        result = d.execute(ssh, f'test ! -L {path} && cd {path} && test -f inputs.tar.gz && '
                           f'test ! -L inputs.tar.gz && echo "{sha}  inputs.tar.gz" | '
                           'sha256sum -c --quiet - && echo verified')
        check(result == 'verified', 'Missing complete shared staging base')


def _space(ssh):
    return int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))


def _record(evidence, binding, receipts, free):
    check(free >= MINIMUM and {p.name for p in evidence.iterdir()} - {'complete.json'} ==
          {p.name for p in receipts}, 'Insufficient space or unexpected retirement evidence')
    for path in receipts:
        check(path.name.endswith(('.preview.json', '.done.json')), 'Unexpected worker receipt')
        if path.name.endswith('.preview.json'):
            done = path.with_name(path.name.removesuffix('.preview.json')+'.done.json')
            check(done in receipts and _read(done) == dict(_read(path), committed=True),
                  'Changed worker retirement proof')
        else:
            check(path.with_name(path.name.removesuffix('.done.json')+'.preview.json') in receipts,
                  'Missing worker preview')
    return dict(binding=binding, free=free,
                files={p.name: d.digest(_regular(p)) for p in receipts},
                bytes=sum(_read(p)['total_bytes'] for p in receipts if p.name.endswith('.done.json')))


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    """Check every dependency before staging, reusing completed worker receipts."""
    guard()
    if folder.parent.name == space.OUTLOOK:
        import outlook_plan as plan
        root, parents, number = space.OUTLOOK, plan.handoff, '1351'
    else:
        import traverse_plan as plan
        root, parents, number = space.TRAVERSE, plan.parents, '1343'
    check(folder.parent == Path('.neural', root).absolute() == plan.TARGET.absolute()
          and key and key == plan.LAUNCH and after == source.TARGET.absolute()/ATTEMPT
          and lease['id'] == space.shared_failed.INSTANCE and lease['gpus'] == len(set(devices)) == len(devices) == 2
          and space.LIVE_BYTES + space.upload_limit(root) == MINIMUM,
          'Changed Traverse scope or reserve')
    token = _read(receipt.with_suffix('.stream'))
    check(token['lease'] == lease and token['claimed'] == str(folder/'claimed.json')
          and token['campaign'] == d.digest(_regular(folder/'selection.json'))
          and token['sha256'] == d.digest(_regular(folder/'claimed.json')) == d.digest(_regular(after/'claimed.json'))
          == space.shared_failed.PINS['claimed.json']
          and d.digest(_regular(after/'selection.json')) == SELECTION
          and _read(after/'deployed.json') == dict(key=source.LAUNCH, devices=devices, attempt=after.name),
          'Changed Traverse claim or Summit deployment')
    bases = follow.staging_bases(folder, receipt, lease['id'], after)
    check_bases(bases)
    paths = {*previous_cleanup(after, devices), *records(source, after), after/'summit.verified.json',
             after/'load.jsonl', folder/'selection.json', folder/'claimed.json',
             *(folder.parent/name for name in summit.PACKAGE)}
    evidence = folder.parent.parent/(f'reclaim-e{number}-'+folder.name)
    complete = evidence/'complete.json'
    staging = [folder/k for k in ('staging.json', 'deployed.json')]
    binding = dict(launch=key, campaign=token['campaign'], selection=SELECTION, devices=devices,
                   summit=d.digest(_regular(after/'summit.verified.json')))
    check(binding['summit'] == parents.REPORT and source.LAUNCH == parents.LAUNCH,
          'Changed Summit terminal proof')
    if any(map(os.path.lexists, (complete, *staging))):
        check(evidence.resolve(strict=True) == evidence, 'Unsafe Traverse receipt')
        record = _read(complete)
        receipts = [p for p in evidence.iterdir() if p != complete]
        check(record == _record(evidence, binding, receipts, record['free']), 'Changed Traverse receipt')
        return
    follow.unstarted(folder, key, after)
    check(follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False)
          == token['campaign'], 'Wrong Traverse claim')
    stamps = {p: tapes._stamp(_regular(p)) for p in paths}

    def verify():
        guard()
        owner._owner(receipt, token, folder)
        check(not any(map(os.path.lexists, (complete, *staging)))
              and all(tapes._stamp(p) == stamp for p, stamp in stamps.items())
              and ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.v.watching(receipt), 'Changed worker, owner or Summit handoff')
        guard()

    verify()
    budget.reserve(16_777_216)
    check(d.devices(ssh, lease['gpu']) == devices, 'Changed Traverse devices')
    _seeds(ssh, bases, verify)
    evidence.mkdir(exist_ok=True)
    check(evidence.resolve(strict=True) == evidence, 'Unsafe Traverse receipt directory')
    receipts = []
    free = _space(ssh)
    if free < MINIMUM or any(evidence.iterdir()):
        secret, = d.credentials(tools, ['r2-checkpoints'])
        for old, launch, selection in _history(after, devices):
            verify()
            check(d.devices(ssh, lease['gpu']) == devices, 'Changed Traverse devices')
            store = d.archives(old.parent.name, secret)['scratch']
            receipts.extend(_study(ssh, old, launch, selection, store, devices, verify, evidence))
            free = _space(ssh)
            print('Verified worker retirement', old.parent.name, 'free', free, flush=True)
            if free >= MINIMUM and set(evidence.iterdir()) == set(receipts):
                break
    _seeds(ssh, bases, verify)
    verify()
    result = _record(evidence, binding, receipts, _space(ssh))
    _save(complete, result)
    check(_read(complete) == result, 'Incomplete Traverse receipt')
    print('Verified Traverse headroom', result['free'], 'retired', result['bytes'], flush=True)
