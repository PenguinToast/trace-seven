"""Reclaim only closed E712 worker copies under the unstaged E721 claim.

Keep the shared delta base, models, ready markers and all recovery archives.
An interrupted preview or commit requires inspection before another attempt.
"""
from functools import partial
import json
import os
import time

import peer_follow
import range_plan
import retire_sequence
import retire_tapes
import shared_plan
import stream_follow as follow
from stream_follow import check, d


def _save(path, record):
    with path.open('x') as out:
        json.dump(record, out, allow_nan=False)
        out.flush()
        os.fsync(out.fileno())


def release(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    guard()
    stop = time.monotonic() + 600
    check(folder.parent == shared_plan.TARGET.resolve() and key == shared_plan.LAUNCH
          and after.parent == range_plan.TARGET.resolve() and after.resolve(strict=True) == after
          and not any(os.path.lexists(p/'sequence.json') for p in (folder, after)),
          'Expected the standalone E712 to E721 handoff')
    follow.unstarted(folder, key, after)
    report = after/'range.verified.json'
    stream = receipt.with_suffix('.stream')
    paths = (receipt, stream, folder/'claimed.json', folder/'selection.json', after/'selection.json',
             after/'deployed.json', after/'campaign.log', after/'outbox/uploads.json', report)
    stamps = [retire_tapes._stamp(path) for path in paths]
    token = json.loads(stream.read_bytes())
    campaign = follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False)
    check(token['lease'] == lease and token['campaign'] == campaign
          and token['claimed'] == str(folder/'claimed.json')
          and json.loads((after/'selection.json').read_bytes())['plan'] == range_plan.LAUNCH
          and json.loads((after/'deployed.json').read_bytes()) ==
          dict(key=range_plan.LAUNCH, devices=devices, attempt=after.name),
          'Changed E721 claim or E712 deployment')

    def verify():
        guard()  # The original stream owner checks the token on every request.
        check(time.monotonic() < stop and time.time()+420 < d.v.project_deadline(receipt, lease)
              and d.v.watching(receipt), 'Insufficient supervised retirement time')
        check(stamps == [retire_tapes._stamp(path) for path in paths]
              and not any(os.path.lexists(folder/k) for k in ('staging.json', 'deployed.json')),
              'Changed retirement evidence or staging')
        check(ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices, 'Changed retirement host or devices')

    def available():
        verify()
        return int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))

    check(peer_follow.signed_off('shared', after, report.name), 'Missing E712 sign-off')
    budget.reserve(8_388_608)  # 40 bounded tape requests, lane inputs and ownership checks.
    before = available()
    print('Before E712 retirement', before, 'free bytes', flush=True)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    store = d.archives(after.parent.name, secret)['scratch']
    args = ssh, after, range_plan.LAUNCH, store
    calls = dict(tapes=partial(retire_tapes.retire, *args, devices=devices, guard=verify, report=report),
                 inputs=partial(retire_sequence.closed_inputs, *args, seed=False, guard=verify))
    # Check both inventories before retiring any copy. The helpers bind their
    # own locks, revalidate local and R2 receipts and require zero remaining.
    previews = {name: call() for name, call in calls.items()}
    tapes, inputs = previews['tapes'], previews['inputs']
    check(all(p['launch'] == range_plan.LAUNCH and p['committed'] is False for p in previews.values())
          and tapes['files'] == 2880 and len(tapes['batches']) == 10 and tapes['total_bytes'] > 0
          and inputs['seed'] is False and set(inputs['slots']) == {'0', '1'}
          and 0 <= inputs['total_bytes'] <= 725_000_000, 'Unexpected E712 retirement inventory')
    for name, preview in previews.items():
        _save(folder/f'{after.parent.name}.{name}.preview.json', preview)
    for name, call in calls.items():
        preview = previews[name]
        if preview['total_bytes']:
            verify()
            done = call(preview=preview)
            check(done == dict(preview, committed=True), 'Changed retirement receipt')
            _save(folder/f'{after.parent.name}.{name}.done.json', done)
            print('Retired E712', name, done['total_bytes'], 'bytes', flush=True)
    print('After E712 retirement', available(), 'free bytes', flush=True)
