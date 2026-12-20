"""E834 operator handoff from E815 under the original stream and upload locks.

Recheck the archived E824/E826 sidecars. E763's seed has now left the four
protected delta bases. Never repeat a partial retirement or stage before a
full verified handoff. No credentials, leases or workers on import.
"""
from functools import partial
from hashlib import sha256
import json
import os
from pathlib import Path

import after_cost_space as previous
import expired_inputs as expired
import expired_workloads
import interaction_plan as study
import interaction_results
import late_plan
import retire_rounds
import retire_sequence as closed
import retire_tapes as tapes
import shared_failed
from shared_space import _save
import stream_follow as follow
from stream_follow import check, d


REPORT = 'interaction.verified.json'
COMPLETE = 'after-interaction.complete.json'
SIDE_SHA = '740930393f7d2103971986d630d93287bd56591042084f41bff97841328f7aba'
LANE_BYTES = 213_970_073 + 134_596_542


def scope(folder, key, after, receipt, instance):
    check(folder.parent == late_plan.TARGET.resolve(strict=True) and key == late_plan.LAUNCH
          and after == expired.ACTIVE.absolute() == after.resolve(strict=True)
          and after.parent.parent == Path('.neural').resolve()
          and instance == shared_failed.INSTANCE and d.digest(receipt) == shared_failed.LEASE
          and d.digest(after/'selection.json') == expired.ANCHOR
          and not any(os.path.lexists(p/'sequence.json') for p in (folder, after)),
          'Unexpected E815 to E834 handoff')


def sidecars(after, *, complete):
    """Authenticate all prior removals and the one newly expired seed."""
    admission = after/previous.COMPLETE
    labels = ['cloud-shared-e721', *(name+'.workloads' for name in expired_workloads.REMAINING)]
    base = expired.RECEIPTS.absolute()
    files = sorted(base/f'{name}.{phase}.json' for name in labels for phase in ('preview', 'done'))
    check(d.digest(admission) == expired_workloads.ADMISSION
          and sha256(b''.join(map(closed._file, files))).hexdigest() == SIDE_SHA,
          'Changed E815 admission or expired receipts')
    retry = [base/f'cloud-shared-e763.{phase}.json' for phase in ('preview', 'done')]
    if complete or any(map(os.path.lexists, retry)):
        check(all(map(shared_failed.regular, retry)), 'Incomplete expired E763 seed retirement')
        first, last = map(expired._read, retry)
        expired._inventory(first, expired.retry.LAUNCH, expired.RETRY_SLOTS)
        check(last == dict(first, committed=True), 'Unconfirmed E763 seed retirement')
        files.extend(retry)
    return [admission, *files]


def proof(folder, key, after, devices):
    paths = [folder/'selection.json', folder/'claimed.json', after/REPORT, after/'selection.json',
             after/'deployed.json', after/'claimed.json', *sidecars(after, complete=True)]
    labels = [study.TARGET.name+'.'+kind for kind in ('tapes', 'inputs')]
    check({p.name for phase in ('preview', 'done') for p in folder.glob('*.'+phase+'.json')} ==
          {f'{label}.{phase}.json' for label in labels for phase in ('preview', 'done')},
          'Incomplete E815 retirement')
    pairs = [(after/'retire-window.intent.json', after/'retire-window.done.json')]
    pairs.extend((folder/(label+'.preview.json'), folder/(label+'.done.json')) for label in labels)
    for preview, done in pairs:
        first, last = map(expired._read, (preview, done))
        check(first['launch'] == study.LAUNCH and first['committed'] is False and first['total_bytes'] > 0
              and last == dict(first, committed=True), 'Unconfirmed E815 retirement')
        paths.extend((preview, done))
    return dict(launch=key, attempt=folder.name, devices=devices,
                proof={str(p): d.digest(p) for p in paths})


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    guard()
    scope(folder, key, after, receipt, lease['id'])
    complete, staging, deployed = [folder/name for name in (COMPLETE, 'staging.json', 'deployed.json')]
    if any(map(os.path.lexists, (complete, staging, deployed))):
        expected = dict(key=key, devices=devices, attempt=folder.name)
        check(os.path.lexists(complete) and (not os.path.lexists(deployed) or os.path.lexists(staging))
              and all(expired._read(p) == expected for p in (staging, deployed) if os.path.lexists(p))
              and expired._read(complete) == proof(folder, key, after, devices),
              'Changed E834 retirement or deployment evidence')
        guard()
        return

    follow.unstarted(folder, key, after)
    stream = receipt.with_suffix('.stream')
    token = expired._read(stream)
    paths = [stream, receipt, folder/'claimed.json', folder/'selection.json', *sidecars(after, complete=False)]
    paths.extend(after/name for name in (REPORT, 'selection.json', 'deployed.json', 'claimed.json',
                                         'campaign.log', 'load.jsonl', 'outbox/uploads.json'))
    paths.extend(after/(name+'.tar.gz') for name in study.SEEDS)
    stamps = {path: tapes._stamp(path) for path in paths}

    def verify():
        guard()
        expired._owner(receipt, token, folder)
        check(token['lease'] == lease and d.v.watching(receipt)
              and ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices, 'Changed supervised worker')
        check(all(tapes._stamp(p) == stamp for p, stamp in stamps.items())
              and not any(os.path.lexists(p) for p in (complete, staging, deployed, after/'sequence.json')),
              'Changed handoff evidence or staging')
        guard()

    def save(path, row):
        _save(path, row)
        stamps[path] = tapes._stamp(path)

    verify()
    check(json.dumps(expired._read(after/REPORT), sort_keys=True, allow_nan=False) ==
          json.dumps(interaction_results.report(after), sort_keys=True, allow_nan=False),
          'Changed E815 terminal report')
    # release() checks the deployment chain, claim and four protected bases,
    # skips the completed E721 receipts and owns the E763 receipt lock.
    before = expired.release(ssh, folder, key, after, receipt, lease, devices, tools, verify, budget)
    verify()
    for path in sidecars(after, complete=True):
        stamps.setdefault(path, tapes._stamp(path))
    print('Before E815 retirement', before, 'free bytes', flush=True)
    spec = follow.retirement_plan(after, (), study.LAUNCH)
    budget.reserve(8_388_608)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    archive = d.archives(study.TARGET.name, secret)['scratch']
    args = ssh, after, study.LAUNCH, archive
    calls = dict(tapes=partial(tapes.retire, *args, devices=devices, guard=verify, report=after/REPORT),
                 inputs=partial(closed.closed_inputs, *args, seed=False, guard=verify))
    previews = {name: call() for name, call in calls.items()}
    t, i = previews['tapes'], previews['inputs']
    check(all(row['committed'] is False and row['launch'] == study.LAUNCH for row in previews.values())
          and t['files'] == 480 and len(t['batches']) == 2 and t['total_bytes'] > 0
          and i['seed'] is False and i['total_bytes'] == LANE_BYTES*2
          and i['slots'] == {k: dict(files=645, missing=0, bytes=LANE_BYTES) for k in ('0', '1')},
          'Unexpected E815 tape or input inventory')
    check(before+t['total_bytes']+i['total_bytes']+148*33_000_000 >= previous.MINIMUM,
          'Insufficient eligible space for E834')
    for name, row in previews.items():
        save(folder/f'{study.TARGET.name}.{name}.preview.json', row)
    verify()
    size = retire_rounds.handoff(ssh, after, spec, archive, devices, verify)
    print('Retired verified E815 intermediate weights', size, 'bytes', flush=True)
    for name, call in calls.items():
        verify()
        budget.reserve(0)
        done = call(preview=previews[name])
        check(done == dict(previews[name], committed=True), 'Changed retirement receipt')
        save(folder/f'{study.TARGET.name}.{name}.done.json', done)
        print('Retired E815', name, done['total_bytes'], 'bytes', flush=True)
    verify()
    free = int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
    print('After E815 retirement', free, 'free bytes', flush=True)
    check(free >= previous.MINIMUM, 'Insufficient space after E815 retirement')
    verify()
    _save(complete, proof(folder, key, after, devices))
