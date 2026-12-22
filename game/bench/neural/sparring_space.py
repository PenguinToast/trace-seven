"""Retire duplicate private inputs from the two closed four-Corp campaigns.

The trusted caller owns the successor exclusively. Its guard checks that same
claim, authenticated worker, devices, lease, watchdog and budget throughout.
Preview first, then pass the entire approved preview back for one attempt.
Never retire a shared seed, study data, weights, tapes or the packing library.
"""
from contextlib import ExitStack
from dataclasses import dataclass
from hashlib import sha256
import json
import os
from pathlib import Path

import async_snapshot
import closed_generations as closed
from dual_queue import digest
from dual_report import require
import grow_follow
import mixed_deploy
import reach_follow
import response_deploy
import retire_inputs
import retire_sequence
from retire_tapes import _stamp
import shared_failed


@dataclass(frozen=True)
class Scope:
    plan: object
    attempt: str
    selection: str
    verified: str
    report: str
    manifest: str
    journal: str
    campaign: str
    files: int
    size: int


SOURCES = {
    'cloud-response-e1189': Scope(
        response_deploy, grow_follow.ATTEMPT, grow_follow.SELECTION, 'response.verified.json',
        '0709d9be89c0ded6de22db2c577be6a91746c400db3eca4a2dff4f9c6ae37b10',
        '1ef54db2147d9087a540d6be18d494020911bb82ce41c8ffc2879ba9a4305d82',
        '9c5b46f90bf28a9fcc5998172e8cc3bfd260c42f67379e80d76b0a882cc9ac3a',
        '2930e5a4d08e1074d6b47c71b4e3a0f2b3c2a4bfc6ef4c701341538deac11ab4',
        2, 296_873_858),
    'cloud-mixed-e1205': Scope(
        mixed_deploy, reach_follow.ATTEMPT, reach_follow.SELECTION, 'mixed.verified.json',
        '82a4ec1c308ad9d81d7bd129d206cd1a5ec6a98c2cf39909779196cecc177433',
        '2ca1b8dffd02d03174c05ad7c66d9a5da62ce1cb922552b480443dbb99fa5d1c',
        'd4eeb30e880f76664b9f5b25e665a02ee3b9e2f358c20088fc0b05188c5b5fcb',
        '830a85df47c6d96f2b1933d5fdf744aecbe2fbdb1c8fee4e7400caf592e16e2f',
        2, 296_883_279),
}


def _pinned(path, expected):
    raw = closed._regular(path).read_bytes()
    require(sha256(raw).hexdigest() == expected, 'Changed sparring evidence: '+path.name)
    return raw


def _inputs(root, spec):
    plan = spec.plan
    checked = plan.build(check=True)
    manifest = json.loads(_pinned(root/'files.json', spec.manifest))
    # Both learners hard-link the Rust actor and sources into their own
    # working directories. Keep every link. Only the per-device package
    # and runtime are disposable single-link files in these deployments.
    targets = {'inputs.tar.gz': checked['inputs'], 'bun': manifest['bun']}
    require(checked['launch'] == plan.LAUNCH and len(targets) == spec.files, 'Changed private inputs')
    return dict.fromkeys(('0', '1'), targets)


def _receipts(folder, spec, store, lanes, guard):
    launch = spec.plan.LAUNCH
    report = json.loads(_pinned(folder/spec.verified, spec.report))
    journal = _pinned(folder/'outbox'/'uploads.json', spec.journal)
    log = _pinned(folder/'campaign.log', spec.campaign).decode('utf-8-sig').splitlines()
    groups = retire_sequence.jobs_for(folder.parent, launch, folder, store)
    jobs = {(launch, job.name): job for group in groups for job in group}
    proofs = report['learners']
    require([[job.name for job in group] for group in groups] == lanes and len(jobs) == 4
            and report['plan'] == launch and report['games'] == 69_120
            and set(proofs) == {name for _, name in jobs}, 'Wrong sparring jobs or report')
    terminal = {(launch, name): tip['archive'] for name, tip in proofs.items()}
    retire_sequence.drained(journal, jobs, terminal)
    finals = {i['job']: i for i in (row['item'] for row in json.loads(journal)['rows']) if i['terminal']}
    protected = {'0': {}, '1': {}}
    for key, job in jobs.items():
        name, expected = job.name, terminal[key]
        tip, item = proofs[name], finals[name]
        path = closed._regular(folder/(name+'.tar.gz'))
        require(tip['name'] == name and tip['terminal'] is True and tip['smoke'] is False
                and tip['count'] == item['metadata']['count'] == 40 and tip['counts']['games'] == 17_280
                and item['step'] == 5 and sum(s.startswith(f'{name} completed 5 40 {expected} ') for s in log) == 1
                and path.stat().st_size == item['size'] and digest(path) == expected,
                'Changed terminal sparring receipt or archive')
        guard()
        archive = job.archive
        records = archive._records()  # QueueArchive verifies scope and terminal ordering.
        require(records and records[-1]['step'] == 5 and records[-1]['complete'] is True
                and records[-1]['sha256'] == expected and records[-1]['size'] == item['size'],
                'Changed terminal R2 receipt')
        latest = records[-1]
        head = archive.client.head_object(Bucket=archive.bucket, Key=archive._payload(latest))
        require(latest['etag'] and head.get('ETag') == latest['etag']
                and head.get('ContentLength') == item['size'], 'Changed terminal R2 payload')
        prefix = f'.neural/{name}/0039.'
        protected[str(job.slot)][prefix+'response.json'] = tip['marker_sha256']
        protected[str(job.slot)][prefix+'pt'] = tip['checkpoint']
    return protected


def closed_inputs(ssh, folder, launch, store, *, devices, guard, preview=None):
    """Preview or apply one full-token retirement under the successor's existing guard."""
    guard()
    folder = Path(folder).absolute()
    run = folder.parent.name
    spec = SOURCES.get(run)
    require(spec and folder == spec.plan.TARGET.absolute()/spec.attempt == folder.resolve(strict=True)
            and launch == spec.plan.LAUNCH and len(set(devices)) == len(devices) == 2
            and (store.bucket, store.run, store.lane, store.root) ==
            (closed.BUCKET, run, 'scratch', f'checkpoints/{run}/scratch/v1/'), 'Wrong sparring scope')
    lanes = spec.plan.lanes()
    outbox = folder/'outbox'
    with ExitStack() as locks:
        opened = [(closed._regular(root/'uploads.lock'), locks.enter_context(async_snapshot._claim(root)))
                  for root in (folder, outbox)]
        paths = [folder/p for p in ('claimed.json', 'selection.json', 'deployed.json', 'load.jsonl',
                                    'campaign.log', 'outbox/uploads.json', spec.verified)]
        paths += [folder/(name+'.tar.gz') for lane in lanes for name in lane]
        paths += [folder.parent/n for n in ('jobs.json', 'lanes.json', 'files.json', 'inputs.tar.gz')]
        stamps = {p: _stamp(closed._regular(p)) for p in paths}

        def check():
            guard()
            require(all(os.path.samestat(closed._regular(p).stat(), os.fstat(f.fileno())) for p, f in opened)
                    and not os.path.lexists(folder/'sequence.json') and not os.path.lexists(folder/'.freezing')
                    and {p.name for p in outbox.iterdir()} == {'uploads.lock', 'uploads.json'}
                    and all(_stamp(closed._regular(p)) == stamp for p, stamp in stamps.items()),
                    'Changed sparring locks, outbox or evidence')

        check()
        _pinned(folder/'claimed.json', shared_failed.PINS['claimed.json'])
        selection = json.loads(_pinned(folder/'selection.json', spec.selection))
        require(selection['plan'] == launch and selection['project'] == run and selection['attempt'] == folder.name
                and selection['lease'] == shared_failed.LEASE and (folder/'load.jsonl').stat().st_size
                and json.loads((folder/'deployed.json').read_bytes()) ==
                dict(key=launch, devices=devices, attempt=folder.name), 'Changed sparring deployment')
        targets = _inputs(folder.parent, spec)
        protected = _receipts(folder, spec, store, lanes, guard)

        def dispatch(pin=None, *, readback=False):
            # Strict mode requires every target to exist. Only a non-mutating
            # post-check may accept missing inputs. The Linux worker still
            # locks both roots and verifies the four successful job exits.
            payload = [launch, lanes, targets, None, False, pin]
            if not readback:
                payload.append(protected)
            command = retire_inputs._command(payload)
            check()
            result = retire_inputs._execute(ssh, command, launch, False, pin)
            check()
            return result

        current = dispatch()
        require(current['slots'] == dict.fromkeys(targets, dict(files=spec.files, bytes=spec.size, missing=0))
                and current['total_bytes'] == 2*spec.size, 'Unexpected sparring input coverage')
        if preview is None:
            return current
        require(current == preview, 'Changed sparring preview')
        result = dispatch(current['token'])
        require(result == dict(current, committed=True), 'Unexpected sparring commit')
        after = dispatch(readback=True)
        require(after['total_bytes'] == 0 and after['slots'] ==
                dict.fromkeys(targets, dict(files=0, bytes=0, missing=spec.files)), 'Incomplete sparring retirement')
        return result
