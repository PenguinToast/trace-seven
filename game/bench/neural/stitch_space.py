"""E1259. Retire only authenticated worker duplicates under the exclusive new claim.

Keep measured weights, every shared staging base, the local archives and R2.
Re-read each closed journal and verify the worker inventory before unlinking.
"""
from functools import partial
import os
from pathlib import Path
import re

import closed_generations as closed
import expired_inputs as owner
import grow_follow
import mixed_deploy
import reach_follow
import reach_plan
import reach_space
import response_deploy
import retire_sequence
import retire_tapes
import route_plan
from shared_space import _save
import stitch_follow as stitch
import stream_follow as follow
from stream_follow import d, check
import stream_space as space


BASES = (reach_plan, mixed_deploy, grow_follow.plan, response_deploy)
# Route's private copies were retired for Reach. Its seed now falls
# outside the four retained bases. All other seeds remain untouched.
CLOSED = {
    'response': (response_deploy, grow_follow.ATTEMPT, grow_follow.SELECTION,
                 '0709d9be89c0ded6de22db2c577be6a91746c400db3eca4a2dff4f9c6ae37b10'),
    'mixed': (mixed_deploy, reach_follow.ATTEMPT, reach_follow.SELECTION,
              '82a4ec1c308ad9d81d7bd129d206cd1a5ec6a98c2cf39909779196cecc177433'),
    'route': reach_space.SOURCES['route'][:4],
}
PRIVATE = {'response': (response_deploy, 2, 296_873_858),
           'mixed': (mixed_deploy, 2, 296_883_279),
           'reach': (reach_plan, 665, 367_740_253)}


def validate(bases, previews):
    check(bases == [(p.TARGET.absolute(), p.LAUNCH) for p in BASES]
          and all(key != route_plan.LAUNCH for _, key in bases)
          and set(previews) == {*PRIVATE, 'route', 'tapes'}, 'Changed Stitch staging bases or scope')
    for label, (plan, count, size) in PRIVATE.items():
        row = previews[label]
        check(row['launch'] == plan.LAUNCH and row['committed'] is row['seed'] is False
              and row['total_bytes'] == 2*size and row['slots'] == {
                  k: dict(files=count, missing=0, bytes=size) for k in ('0', '1')},
              'Changed private copies for '+label)
    expired = previews['route']
    slots = {k: dict(files=0, missing=675, bytes=0) for k in ('0', '1')}
    slots['inputs'] = dict(files=1, missing=0, bytes=146_443_830)
    check(expired['launch'] == route_plan.LAUNCH and expired['seed'] is True
          and expired['committed'] is False and expired['total_bytes'] == 146_443_830
          and expired['slots'] == slots, 'Changed expired Route package')

    # The exact file and byte counts come from two independently checked
    # terminal archives. Failed simulations can add a bounded set of repairs.
    t = previews['tapes']
    check(t['launch'] == reach_plan.LAUNCH and t['committed'] is False
          and len(t['batches']) == 240//retire_tapes.BATCH, 'Wrong Reach source')
    files = size = 0
    for part in t['batches']:
        check(part['launch'] == t['launch'] and part['committed'] is part['seed'] is False
              and set(part['slots']) == {'0', '1'} and re.fullmatch('[a-f0-9]{64}', part['token'])
              and part['total_bytes'] == sum(s['bytes'] for s in part['slots'].values()),
              'Unexpected tape inventory')
        for s in part['slots'].values():
            check(s['missing'] == 0 and s['bytes'] > 0 and 144 <= s['files'] <= 288,
                  'Incomplete tape batch')
            files += s['files']
            size += s['bytes']
    check((files, size) == (t['files'], t['total_bytes']), 'Wrong tape coverage')
    return sum(row['total_bytes'] for row in previews.values())


def evidence(devices):
    previous, paths = {}, []
    for name, (plan, attempt, selected, report) in CLOSED.items():
        old = previous[name] = plan.TARGET.absolute()/attempt
        proof = old/f'{name}.verified.json'
        check(d.digest(closed._regular(old/'selection.json')) == selected
              and d.digest(closed._regular(old/'claimed.json')) == space.shared_failed.PINS['claimed.json']
              and d.digest(closed._regular(proof)) == report
              and owner._read(old/'deployed.json') == dict(key=plan.LAUNCH, devices=devices, attempt=attempt),
              'Changed closed study '+name)
        paths.extend((proof, *records(plan, old)))
    return previous, paths


def records(plan, old):
    yield from (old/k for k in ('selection.json', 'claimed.json', 'deployed.json',
                                'campaign.log', 'outbox/uploads.json'))
    yield from (old.parent/k for k in ('inputs.tar.gz', 'jobs.json', 'lanes.json', 'files.json'))
    yield from (old/(job['name']+'.tar.gz') for job in plan.jobs())


def actions(ssh, prior, devices, secret, verify):
    import sparring_space
    calls = {}
    for name, old in prior.items():
        plan = CLOSED[name][0] if name in CLOSED else reach_plan
        store = d.archives(plan.TARGET.name, secret)['scratch']
        check(store.bucket == closed.BUCKET, 'Unexpected checkpoint store')
        args = ssh, old, plan.LAUNCH, store
        if name in ('response', 'mixed'):
            calls[name] = partial(sparring_space.closed_inputs, *args, devices=devices, guard=verify)
        else:
            check(name in ('route', 'reach'), 'Unknown training source')
            calls[name] = partial(retire_sequence.closed_inputs, *args, seed=name == 'route', guard=verify)
            if name == 'reach':
                calls['tapes'] = partial(retire_tapes.retire, *args, devices=devices, guard=verify,
                                         report=old/'reach.verified.json')
    return calls


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    guard()
    check(key == stitch.plan.LAUNCH and folder.parent == Path('.neural', space.STITCH).absolute(),
          'Wrong successor')
    proof, _ = stitch.contract(folder, receipt, lease['id'], after)
    bases = follow.staging_bases(folder, receipt, lease['id'], after)
    previous, paths = evidence(devices)
    previous['reach'] = after
    paths.extend((folder/'selection.json', folder/'claimed.json', proof, *records(reach_plan, after)))
    complete = folder/'retired-copies.json'
    pending = folder/'retire-copies.preview.json'
    staging = [folder/p for p in ('deployed.json', 'staging.json')]

    def record():
        previews = owner._read(pending)
        validate(bases, previews)
        return dict(launch=key, devices=devices, files={str(p): d.digest(p) for p in [*paths, pending]},
                    committed={k: dict(v, committed=True) for k, v in previews.items()})

    if os.path.lexists(complete) or any(map(os.path.lexists, staging)):
        check(owner._read(complete) == record(), 'Changed Stitch cleanup receipts')
        return
    follow.unstarted(folder, key, after)
    token = owner._read(receipt.with_suffix('.stream'))
    check(not os.path.lexists(pending) and token['lease'] == lease and
          follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False) == token['campaign'],
          'Inspect interrupted Stitch cleanup')
    stamps = {p: retire_tapes._stamp(p) for p in paths}

    def verify():
        guard()
        owner._owner(receipt, token, folder)
        check(not any(map(os.path.lexists, [complete, *staging]))
              and all(retire_tapes._stamp(p) == t for p, t in stamps.items())
              and ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices and d.v.watching(receipt),
              'Changed predecessor, worker or owner')
        guard()

    verify()
    budget.reserve(8_388_608)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    calls = actions(ssh, previous, devices, secret, verify)
    previews = {name: action() for name, action in calls.items()}
    eligible = validate(bases, previews)
    minimum = space.LIVE_BYTES+space.upload_limit(space.STITCH)
    free = int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
    check(free+eligible >= minimum, 'Insufficient eligible duplicates')
    verify()
    _save(pending, previews)
    stamps[pending] = retire_tapes._stamp(pending)
    expected = record()
    for name, action in calls.items():
        verify()
        budget.reserve(0)
        check(action(preview=previews[name]) == expected['committed'][name], 'Changed removal receipt')
        print('Verified closed copies retired', name, previews[name]['total_bytes'], flush=True)
    verify()
    check(expected == record(), 'Changed retirement evidence')
    _save(complete, expected)
    print('Verified closed worker duplicates', eligible, 'bytes', flush=True)
