"""Read-only inventory of archived schedules on the retained E803 deployment.

The byte totals describe the archives, not available disk. Only an exclusive
handoff owner can establish live presence. Keep the evidence context open for
the strict worker preview and obtain fresh evidence for any subsequent use.
The caller's guard checks successor ownership, host, devices, lease and spend.
"""
from contextlib import contextmanager, ExitStack
from dataclasses import dataclass
import json
import os
from pathlib import Path
import re

import async_snapshot
from dual_report import digest, require
import heads_replicates as heads
import retire_rounds
from retire_sequence import _file, drained, jobs_for
import retire_tapes as tapes
import shared_failed


# Every selection commits to the entire preceding selection. Stop at the
# oldest reviewed sparse study. Never infer eligibility from a directory.
ANCHOR = '44034433598ddfa3a005dd167ea61d2f74d8a2b1e17108ca79c6409d2c09a4c4'
ANCHOR_REPORT = ('cost', 66_394_896, '21366d82ec29d9e4b43c583a1f16b4e219cae7035f43b0c681bd7b4cc898b9f8')
STUDIES = {
    # Original report label, four schedules in bytes, original report SHA-256.
    'cloud-balance-e786': ('balance', 66_395_376,
        '5f3506748c67cb64c0fca70605ed6cf0e65a797648194e747328d0497d28836d'),
    'cloud-mechanics-e770': ('mechanics', 66_395_696,
        '6afb74fac54d8cd6f43f176434d402c2e0ac9c900159c52053b69b55fdfb3a66'),
    'cloud-group-e549': ('group', 66_395_056,
        '615e463a71f7b38d6f342a25e8416158ff3e5888c7f7475e969a39142c2cf6f5'),
    'cloud-switch-e546': ('switch', 66_395_216,
        'd661dbf5b6018907c260ef970cf6a7326d132965c7c697f1b7752b1eac89911f'),
    'cloud-peer-cd-e541': ('peer', 66_394_896,
        '0031209af9a46862deb2998a1cd6eec68cd4571642aa45179080e4f239bd7e3e'),
    'cloud-peer-ab-e541': ('peer', 66_394_896,
        'b9ce3c85c288d79a2085dea13f6de2adae5dd6e01664a1ba6002f75ad7497835'),
    'cloud-order-e521': ('order', 66_395_056,
        '5172e6ff94aa363927e30c2ad300411fc99381d9866fc705c2f395f913291d70'),
    'cloud-trace-e513': ('trace', 66_395_056,
        '98bedda04af5da22ff25dc8cd00fb2f5def70282a7678e560c751486f59bbdee'),
    'cloud-pairing-e494': ('pairing', 66_395_376,
        '0ce526271f0a06e0e2fbd7ee1ccdd7a8ddca731aa55d032a3a9e50fcbf93365e'),
    'cloud-soft-e484': ('soft', 66_394_896,
        '59cc65f0889dba8b9d4ba33b97e8087061f7cfafbe8deb468c00651337b345a8'),
    'cloud-warm-e475': ('warm', 66_394_896,
        'eb97e5f20aab991eb2dd56628dba797907729e89745f348619c6203661365db8'),
    'cloud-mix-e465': ('mix', 66_394_736,
        '0242e6fd59855ae17a6b02d7ee130c7ac99db38077dff13b4dd87153dc34b052'),
    'cloud-tail-e455': ('tail', 66_394_896,
        'fe37e295657b33b5a45c7fe51caa434a0981a26d6534b7af8475c4fa09a65ea1'),
    'cloud-window-e449': ('window', 66_395_216,
        '79764676064dd90ccfedd5ec898e17ea8ea3927a9619044e47d295ca35fdbc63'),
}


@dataclass(frozen=True)
class Group:
    folder: Path
    launch: str
    size: int
    report: Path
    sha: str
    after: Path
    receipt: Path
    devices: tuple

    @property
    def project(self):
        return self.folder.parent.name


def inventory(after, receipt, devices, *, include_anchor=False):
    """Check the pinned selection chain and signed-off reports without a store."""
    # Keep the original handoff restricted to its original studies. The
    # deployed successor may separately request the now-closed anchor.
    require(type(include_anchor) is bool, 'Invalid schedule scope')
    studies = {'cloud-cost-e803': ANCHOR_REPORT, **STUDIES} if include_anchor else STUDIES
    base = Path('.neural').resolve(strict=True)
    lease = digest(_file(receipt))
    require(lease == shared_failed.LEASE and len(devices) == len(set(devices)) == 2
            and after.parent == base/'cloud-cost-e803',
            'Unexpected E803 deployment')
    folder, expected, result, seen = after, None, [], set()
    while True:
        project = folder.parent.name
        require(project not in seen and re.fullmatch('attempt-[0-9a-f]{32}', folder.name)
                and not os.path.lexists(folder/'sequence.json'), 'Expected an individual deployment')
        seen.add(project)
        raw = _file(folder/'selection.json')
        selection = json.loads(raw)
        previous = selection.pop('after')
        launch = selection['plan']
        require(selection == dict(project=project, attempt=folder.name, plan=launch, lease=lease)
                and (digest(raw) == ANCHOR if expected is None else expected == dict(selection, sha256=digest(raw)))
                and digest(_file(folder/'claimed.json')) == shared_failed.PINS['claimed.json']
                and json.loads(_file(folder/'deployed.json')) ==
                dict(key=launch, devices=list(devices), attempt=folder.name), 'Changed deployment history')
        if project in studies:
            label, size, sha = studies[project]
            report = folder/(label+'.verified.json')
            if not os.path.lexists(report):
                report = folder.parent/report.name
            require(tapes._report_location(folder, report) and digest(_file(report)) == sha,
                    'Changed archived workload report')
            result.append(Group(folder, launch, size, report, sha, after, receipt, tuple(devices)))
        if project == 'cloud-window-e449':
            require([g.project for g in result] == list(studies), 'Missing archived schedule study')
            return tuple(result)
        require(re.fullmatch('cloud-[a-z0-9-]+', previous['project'])
                and re.fullmatch('attempt-[0-9a-f]{32}', previous['attempt']), 'Invalid deployment path')
        expected = previous
        folder = base/previous['project']/previous['attempt']


def _schedules(path, job, device, sha, size):
    files, hashes = heads.read_archive(path, job, sha, extended=True, curve=True)
    require(device['archive'] == sha and device['window']['measured'] ==
            {k: v for k, v in hashes.items() if k.endswith('.pt')}, 'Different archived weights')
    # Rebuild all 80 marker commitments, including each physical schedule.
    # Protect every marker, scratch.pt and both lanes at 16, 20 and 40.
    _, protected = retire_rounds._window_targets(path, job, device)
    names = ('lane0-workload.json', 'lane1-workload.json')
    require(all(4*len(files[k]) == size for k in names), 'Different archived schedule size')
    return {job['outputs'][0]+'/'+k: hashes[k] for k in names}, protected


@contextmanager
def evidence(group, store, guard, *, include_anchor=False):
    """Yield names, batches, proof and guard for the existing strict worker protocol."""
    def current():
        return group in inventory(group.after, group.receipt, group.devices, include_anchor=include_anchor)

    guard()
    folder, launch = group.folder, group.launch
    require(current() and store.run == group.project and store.lane == 'scratch', 'Wrong schedule scope')
    spec = tapes._protocol(group.project, launch)
    with ExitStack() as locks:
        held = []
        for directory in (folder, folder/'outbox'):
            _file(directory/'uploads.lock')
            held.append(locks.enter_context(async_snapshot._claim(directory)))
        paths = [group.report, *(folder/p for p in ('deployed.json', 'selection.json', 'claimed.json',
                                                    'load.jsonl', 'campaign.log', 'outbox/uploads.json'))]
        raw = {p.name: _file(p) for p in paths}
        proof = {key: digest(value) for key, value in raw.items()}
        require(proof[group.report.name] == group.sha and raw['load.jsonl'] and spec.rounds == 40,
                'Unverified study or report')
        jobs, _ = heads.plan(folder.parent, study=spec)
        groups = jobs_for(folder.parent, launch, folder, store)
        require([len(g) for g in groups] == [1, 1] and [j.spec for j, in groups] == jobs,
                'Changed archived learner assignment')
        terminal = heads.receipts(folder/'campaign.log', folder, study=spec)
        drained(raw['uploads.json'], {(launch, j.name): j for j, in groups},
                {(launch, k): v for k, v in terminal.items()})
        names, targets, protected, stamps = [], {}, {}, {}
        devices = json.loads(raw[group.report.name])['devices']
        for slot, ((job,), device) in enumerate(zip(groups, devices, strict=True)):
            guard()
            require(job.slot == device['slot'] == slot and job.name == device['job'] == list(spec.seeds)[slot],
                    'Changed schedule placement')
            path = folder/(job.name+'.tar.gz')
            stamps[path] = tapes._stamp(path)
            sha = terminal[job.name]
            retire_rounds._verified(job.archive, path, sha)
            targets[str(slot)], protected[str(slot)] = _schedules(path, job.spec, device, sha, group.size)
            names.append([job.name])
        batches = [(targets, protected, {'0': group.size//2, '1': group.size//2})]
        snapshot = json.dumps([names, batches, proof], sort_keys=True)

        def verify():
            require(all(not lock.closed for lock in held), 'Expired schedule evidence')
            guard()
            require(json.dumps([names, batches, proof], sort_keys=True) == snapshot
                    and current()
                    and all(digest(_file(p)) == proof[p.name] for p in paths)
                    and all(tapes._stamp(p) == stamp for p, stamp in stamps.items()), 'Changed schedule evidence')

        verify()
        yield names, batches, proof, verify
