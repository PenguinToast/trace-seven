"""Retire only the eight archived deal schedules of the closed E542 and E712 studies.

Trusted handoff caller only. The guard must authenticate the retained worker,
the exclusive unstaged successor, the chain through E763, devices, watchdog
and budget. Save both previews before applying either. Keep all local and R2
archives, worker delta bases, checkpoints, update markers and game evidence.
"""
from contextlib import ExitStack
import json
import os
from pathlib import Path

import async_snapshot
from dual_report import digest, require
import heads_replicates as heads
import range_plan
import retire_rounds
from retire_sequence import _file, drained, jobs_for
import retire_tapes as tapes
import span_plan


# Original standalone selections and signed-off reports, including both
# archive digests and the exact per-lane workload hashes. Bytes per lane.
STUDIES = {
    'cloud-span-e542': (span_plan, 'span.verified.json', 99_631_513,
                        '59d95bdbeba2a271f602375069aacc6f4493f051e581fcc3c63923a3d43bd45c',
                        '317c7e7107271ca8b0d7d7f3cfaa7b0db74ce7a2370bae810f168d47611759f4'),
    'cloud-range-e712': (range_plan, 'range.verified.json', 99_494_972,
                         'bc7e0320d6bcd88d2c5e3dc05ed89f08179e74b9d6e65731ea3133b6c88c47bf',
                         '72bcd6f4fb59cce4c50f3053f63f69b8d37238782854c6c67c51a89d6215c072'),
}


def _targets(path, plan, slot, job, device, sha):
    require(job == plan.jobs()[slot] and device['slot'] == slot and device['job'] == job['name']
            and device['archive'] == sha, 'Changed archived job or slot')
    # Rebuild the complete terminal window. Every ready marker must commit
    # to the physical schedule in its lane. Protect both scored boundaries.
    rows = tapes._archive(path, job, sha, device, 240)
    protected = rows[119][1] | rows[239][1]
    name = job['name']
    targets = {}
    for i in (0, 1):
        lane = f'lane{i}'
        expected = plan.WORKLOADS[f'{name}-{i}']
        require(device['detail']['training'][lane]['workload'] == expected
                and device['training'][lane]['updates'] == 240, 'Changed terminal workload')
        targets[f'.neural/{name}/{lane}-workload.json'] = expected
    require(set(protected) == {f'.neural/{name}/lane{i}/{n}.ready.json'
                               for i in (0, 1) for n in ('0119', '0239')}, 'Missing scored markers')
    return targets, protected


def retire(ssh, folder, launch, store, *, devices, guard, report, preview=None):
    """Preview one pair, or revalidate the exact preview, apply and read back zero."""
    guard()
    root, outbox = folder.parent, folder/'outbox'
    require(root.name in STUDIES, 'Only E542 and E712 have reviewed workload copies')
    plan, filename, size, selection_sha, report_sha = STUDIES[root.name]
    require(folder.resolve(strict=True) == folder and root == plan.TARGET.absolute()
            and root.parent == Path('.neural').resolve() and report == folder/filename
            and launch == plan.LAUNCH and store.run == root.name and store.lane == 'scratch'
            and not os.path.lexists(folder/'sequence.json') and len(set(devices)) == len(devices) == 2,
            'Expected the original standalone deployment')
    spec = tapes._protocol(root.name, launch)
    with ExitStack() as locks:
        for directory in (folder, outbox):
            _file(directory/'uploads.lock')
            locks.enter_context(async_snapshot._claim(directory))
        paths = (report, folder/'selection.json', folder/'deployed.json', folder/'campaign.log',
                 outbox/'uploads.json', folder/'load.jsonl')
        raw = {p.name: _file(p) for p in paths}
        proof = {key: digest(data) for key, data in raw.items()}
        selection = json.loads(raw['selection.json'])
        require(proof[filename] == report_sha and proof['selection.json'] == selection_sha
                and selection['project'] == root.name and selection['attempt'] == folder.name
                and selection['plan'] == launch and raw['load.jsonl']
                and json.loads(raw['deployed.json']) == dict(key=launch, attempt=folder.name, devices=devices),
                'Changed workload retirement evidence')
        groups = jobs_for(root, launch, folder, store)
        require([len(g) for g in groups] == [1, 1], 'Expected two dedicated workers')
        terminal = heads.receipts(folder/'campaign.log', folder, study=spec)
        drained(raw['uploads.json'], {(launch, j.name): j for j, in groups},
                {(launch, k): v for k, v in terminal.items()})
        names, stamps, targets, protected = [], {}, {}, {}
        for slot, ((job,), device) in enumerate(zip(groups, json.loads(raw[filename])['devices'], strict=True)):
            guard()
            require(job.slot == slot and job.name == list(spec.seeds)[slot], 'Wrong worker placement')
            path = folder/(job.name+'.tar.gz')
            stamps[path] = tapes._stamp(path)
            sha = terminal[job.name]
            retire_rounds._verified(job.archive, path, sha)
            targets[str(slot)], protected[str(slot)] = _targets(path, plan, slot, job.spec, device, sha)
            names.append([job.name])

        def check():
            guard()
            require(all(digest(_file(p)) == proof[p.name] for p in paths)
                    and all(tapes._stamp(p) == stamp for p, stamp in stamps.items()),
                    'Changed workload proof before dispatch')

        batch = targets, protected, {'0': 2*size, '1': 2*size}
        return tapes._retire(ssh, launch, names, [batch], proof, check, preview)
