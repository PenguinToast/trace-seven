"""Reclaim verified copies on the retained worker between E763 and E770.

Called only by the exclusive, unstaged E770 stream owner. Preserve every
shared delta base, scored checkpoint, terminal archive and failed E721 file.
An interrupted retirement requires inspection before another attempt.
"""
from functools import partial
import json
import os
from pathlib import Path
import re
import time

import peer_follow
import retire_rounds
import retire_sequence
import retire_tapes
import retire_workloads
import shared_failed
import shared_retry_plan as shared
from shared_space import _save
import stream_follow as follow
from stream_follow import check, d


# Each selection commits to its predecessor's full selection SHA. E721 was
# captured as a failure and must not be interpreted as a successful study.
SELECTION = '6d428402851735fddc9a0ca8ad2d59fcb6cdc65c8580b7127a2e5b420373b133'
HISTORY = ('cloud-shared-e763', 'cloud-shared-e721', 'cloud-range-e712', 'cloud-encoder-e631',
           'cloud-union-e606', 'cloud-tiling-e599', 'cloud-readout-e593', 'cloud-streams-e578',
           'cloud-baseline-e565', 'cloud-phase-e556', 'cloud-group-e549', 'cloud-switch-e546',
           'cloud-span-e542')


def _closed(after, receipt, devices):
    lease = d.digest(receipt)
    selected = dict(project=shared.TARGET.name, attempt=after.name, lease=lease,
                    plan=shared.LAUNCH, sha256=SELECTION)
    history = {}
    for project in HISTORY:
        check(selected['project'] == project and selected['lease'] == lease
              and re.fullmatch('attempt-[0-9a-f]{32}', selected['attempt']), 'Broken selection chain')
        past = after.parent.parent/project/selected['attempt']
        check(past.resolve(strict=True) == past and not os.path.lexists(past/'sequence.json'),
              'Expected an individual deployment')
        path = past/'selection.json'
        identity = json.loads(retire_sequence._file(path))
        prior = identity.pop('after', None)
        check(dict(identity, sha256=d.digest(path)) == selected
              and d.digest(past/'claimed.json') == shared_failed.PINS['claimed.json']
              and json.loads(retire_sequence._file(past/'deployed.json')) ==
              dict(key=selected['plan'], devices=devices, attempt=past.name),
              'Changed predecessor selection, claim or deployment')
        history[project] = past
        selected = prior
    return history


def release(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    import mechanics_plan

    guard()
    check(folder.parent == mechanics_plan.TARGET.resolve(strict=True) and key == mechanics_plan.LAUNCH
          and after.parent == shared.TARGET.resolve(strict=True) and after.resolve(strict=True) == after
          and after.parent.parent == Path('.neural').resolve() and len(devices) == len(set(devices)) == 2,
          'Expected the standalone E763 to E770 handoff')
    follow.unstarted(folder, key, after)
    stream = receipt.with_suffix('.stream')
    token = json.loads(retire_sequence._file(stream))
    campaign = follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False)
    check(token['lease'] == lease and token['campaign'] == campaign
          and token['claimed'] == str(folder/'claimed.json')
          and token['sha256'] == d.digest(folder/'claimed.json') == shared_failed.PINS['claimed.json'],
          'Changed E770 claim')
    history = _closed(after, receipt, devices)
    failed = history['cloud-shared-e721']
    check(shared_failed.captured(failed), 'Changed failed E721 evidence')
    report = after/'shared.verified.json'
    paths = [receipt, stream, folder/'claimed.json', folder/'selection.json', report]
    for past in history.values():
        paths.extend(past/p for p in ('selection.json', 'claimed.json', 'deployed.json'))
    for past in (after, history['cloud-range-e712'], history['cloud-span-e542']):
        paths.extend(past/p for p in ('campaign.log', 'outbox/uploads.json', 'load.jsonl'))
        plan = shared if past == after else retire_workloads.STUDIES[past.parent.name][0]
        paths.extend(past/(name+'.tar.gz') for name in plan.SEEDS)
        if past != after:
            paths.append(past/retire_workloads.STUDIES[past.parent.name][1])
    stamps = {p: retire_tapes._stamp(p) for p in paths}
    check(peer_follow.signed_off('mechanics', after, report.name), 'Missing E763 sign-off')

    def verify():
        guard()
        check(d.v.watching(receipt) and time.time()+420 < d.v.project_deadline(receipt, lease),
              'Insufficient supervised retirement time')
        check(all(retire_tapes._stamp(p) == stamp for p, stamp in stamps.items())
              and not any(os.path.lexists(folder/p) for p in ('staging.json', 'deployed.json'))
              and not any(os.path.lexists(p/'sequence.json') for p in (folder, *history.values())),
              'Changed retirement evidence or staging')
        check(ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices, 'Changed retirement host or devices')
        guard()

    def record(label, stage, row):
        path = folder/f'{label}.{stage}.json'
        _save(path, row)
        stamps[path] = retire_tapes._stamp(path)

    def available():
        verify()
        return int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))

    def recheck():
        verify()
        budget.reserve(0)  # Refresh live contract terms after long archive readbacks.
        check(shared_failed.captured(failed), 'Changed failed E721 evidence')
        guard()

    budget.reserve(8_388_608)
    print('Before E770 retirement', available(), 'free bytes', flush=True)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    store = d.archives(shared.TARGET.name, secret)['scratch']
    spec = follow.retirement_plan(after, (), shared.LAUNCH)
    args = ssh, after, shared.LAUNCH, store
    tapes = shared.TARGET.name+'.tapes'
    inputs = shared.TARGET.name+'.inputs'
    calls = {
        tapes: partial(retire_tapes.retire, *args, devices=devices, guard=verify, report=report),
        inputs: partial(retire_sequence.closed_inputs, *args, seed=False, guard=verify),
    }
    for project in ('cloud-range-e712', 'cloud-span-e542'):
        plan, filename, *_ = retire_workloads.STUDIES[project]
        past = history[project]
        calls[project+'.workloads'] = partial(
            retire_workloads.retire, ssh, past, plan.LAUNCH, d.archives(project, secret)['scratch'],
            devices=devices, guard=verify, report=past/filename)

    # Check all four duplicate inventories before retiring any copy. The
    # window handoff has its own preview, R2 readback and durable intent.
    previews = {label: call() for label, call in calls.items()}
    t, i = previews[tapes], previews[inputs]
    check(all(row['committed'] is False for row in previews.values())
          and t['launch'] == i['launch'] == shared.LAUNCH and t['files'] == 480
          and len(t['batches']) == 2 and t['total_bytes'] > 0 and i['seed'] is False
          and set(i['slots']) == {'0', '1'} and 0 < i['total_bytes'] <= 725_000_000,
          'Unexpected E763 retirement inventory')
    for project, (plan, _, size, *_) in retire_workloads.STUDIES.items():
        row = previews[project+'.workloads']
        check(row['launch'] == plan.LAUNCH and row['files'] == 4 and len(row['batches']) == 1
              and row['total_bytes'] == 4*size, 'Unexpected archived workload inventory')
    verify()
    for label, preview in previews.items():
        record(label, 'preview', preview)
    size = retire_rounds.handoff(ssh, after, spec, store, devices, recheck)
    print('Retired E763 verified intermediate weights', size, 'bytes', flush=True)
    for label, call in calls.items():
        recheck()
        done = call(preview=previews[label])
        check(done == dict(previews[label], committed=True), 'Changed retirement receipt')
        record(label, 'done', done)
        print('Retired', label, done['total_bytes'], 'bytes', flush=True)
    print('After E770 retirement', available(), 'free bytes', flush=True)
