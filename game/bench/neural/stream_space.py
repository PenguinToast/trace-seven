"""Reclaim closed Scratch workspaces under the next exclusive dual claim.

Retain the originals, every remote staging base, every measured checkpoint
and both terminal archives. No directory scans or partial deletion retries.
"""
from functools import partial
import os
from pathlib import Path

import expired_inputs as owner
import late_plan
import retire_rounds
import retire_sequence
import retire_tapes
import shared_failed
from shared_space import _save
import stream_follow as follow
from stream_follow import check, d
import stream_plan


REPORT = 'late.verified.json'
PRIOR = late_plan.TARGET/'attempt-c8edbc2eead0418aab2356716eae3b26'
SELECTION = '9dfaa3d0e274226cc59b3f6afb90aca65fa42b7e9bdf8586c4fb7d89e5a38a93'
SIGNED = '81482a6ff87218f8048ddadaef415416c17fcad26b8879fb795ce7de73676cb5'
# E844 has 160 new 31.3 MB optimizer states and under 1 GB of staged
# inputs. Reserve more space for training than the original 6 GB, and
# bound the concurrent snapshot backlog separately on this same plan.
LIVE_BYTES = 7_000_000_000
UPLOAD_BYTES = 4_000_000_000
MINIMUM = LIVE_BYTES + UPLOAD_BYTES


def scope(folder, key, after, receipt, instance):
    check(folder.parent == stream_plan.TARGET.resolve(strict=True) and key == stream_plan.LAUNCH
          and after == PRIOR.absolute() == after.resolve(strict=True)
          and after.parent.parent == receipt.parent.parent.parent == Path('.neural').resolve()
          and instance == shared_failed.INSTANCE and d.digest(receipt) == shared_failed.LEASE
          and d.digest(after/'selection.json') == SELECTION and d.digest(after/REPORT) == SIGNED
          and not any(os.path.lexists(p/'sequence.json') for p in (after, folder)),
          'Wrong stream handoff')


def inventory(previews):
    t, i = previews['tapes'], previews['inputs']
    check(all(row['launch'] == late_plan.LAUNCH and row['committed'] is False for row in (t, i))
          and t['files'] == 480 and len(t['batches']) == 2 and t['total_bytes'] == 178_140_819
          and i['seed'] is False and i['total_bytes'] == 2*269_455_208
          and i['slots'] == {s: dict(files=634, bytes=269_455_208, missing=0) for s in ('0', '1')},
          'Unexpected tape or input preview')


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    guard()
    scope(folder, key, after, receipt, lease['id'])
    complete = folder/'retired-predecessor.json'
    staging = [folder/name for name in ('staging.json', 'deployed.json')]
    stream = receipt.with_suffix('.stream')
    token = owner._read(stream)
    evidence = [folder/'selection.json', folder/'claimed.json', after/'selection.json',
                after/'deployed.json', after/REPORT, after/'outbox/uploads.json',
                *(after/(job+'.tar.gz') for job in late_plan.SEEDS)]
    receipts = [(after/'retire-window.intent.json', after/'retire-window.done.json')]
    for label in ('tapes', 'inputs'):
        receipts.append(tuple(folder/f'{late_plan.TARGET.name}.{label}.{stage}.json'
                              for stage in ('preview', 'done')))

    def proof():
        paths = list(evidence)
        for first, last in receipts:
            preview = owner._read(first)
            check(preview['committed'] is False and preview['launch'] == late_plan.LAUNCH
                  and owner._read(last) == dict(preview, committed=True), 'Unconfirmed retirement')
            paths.extend((first, last))
        return dict(launch=key, devices=devices, files={str(p): d.digest(p) for p in paths})

    if os.path.lexists(complete) or any(map(os.path.lexists, staging)):
        check(owner._read(complete) == proof(), 'Changed stream space receipts')
        return
    follow.unstarted(folder, key, after)
    check(not any(os.path.lexists(p) for pair in receipts for p in pair), 'Inspect interrupted retirement')
    stamps = {p: retire_tapes._stamp(p) for p in [stream, receipt, *evidence]}

    def verify():
        guard()
        owner._owner(receipt, token, folder)
        check(token['lease'] == lease and d.v.watching(receipt)
              and ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices
              and all(retire_tapes._stamp(p) == s for p, s in stamps.items())
              and not any(map(os.path.lexists, [complete, *staging])), 'Lost stream ownership')
        guard()

    verify()
    spec = follow.retirement_plan(after, (), late_plan.LAUNCH)
    budget.reserve(8_388_608)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    archive = d.archives(late_plan.TARGET.name, secret)['scratch']
    args = ssh, after, late_plan.LAUNCH, archive
    calls = dict(tapes=partial(retire_tapes.retire, *args, devices=devices, guard=verify, report=after/REPORT),
                 inputs=partial(retire_sequence.closed_inputs, *args, seed=False, guard=verify))
    previews = {name: call() for name, call in calls.items()}
    inventory(previews)
    before = int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
    check(before+sum(row['total_bytes'] for row in previews.values())+148*29_000_000 >= MINIMUM,
          'Insufficient eligible duplicates')
    print('Verified terminal pair and eligible duplicates, free bytes', before, flush=True)
    for name, (first, _) in zip(calls, receipts[1:], strict=True):
        _save(first, previews[name])
        stamps[first] = retire_tapes._stamp(first)
    size = retire_rounds.handoff(ssh, after, spec, archive, devices, verify)
    print('Retired unscored intermediate states', size, flush=True)
    for (name, call), (_, last) in zip(calls.items(), receipts[1:], strict=True):
        verify()
        budget.reserve(0)
        result = call(preview=previews[name])
        check(result == dict(previews[name], committed=True), 'Changed removal receipt')
        _save(last, result)
        print('Retired verified worker copies', name, result['total_bytes'], flush=True)
    verify()
    _save(complete, proof())
    print('Free bytes after cleanup', d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'), flush=True)
