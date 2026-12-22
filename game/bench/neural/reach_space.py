"""E1239. Reclaim duplicate Lag and Route inputs under Reach's exclusive claim.

Keep all four shared deployment bases and all measured and recovery weights.
Use the existing closed study archive checks and exact Linux file inventories.
"""
from functools import partial
import os
from pathlib import Path

import closed_generations as closed
import expired_inputs as owner
import lag_plan
import reach_follow as reach
import retire_sequence
import retire_tapes
import route_plan
from shared_space import _save
import stream_follow as follow
from stream_follow import d, check
import stream_space as space


# Device copies in both studies are closed. Lag's shared staging package
# is outside the four-base window, while Route's must remain available.
SOURCES = {
    'lag': (lag_plan, space.LAG_ATTEMPT, space.LAG_SELECTION,
            '1d4481888eeb0fd785aaad552f1e3e10d5e6e26041d97609f218c27c2d4e804e', 669, 304_474_198, 146_244_670),
    'route': (route_plan, space.ROUTE_ATTEMPT, space.ROUTE_SELECTION,
              '930acf4dc9e5cc33098c0f24dfbf6499640efde30e5c5c3fb2fb8a10f3961984', 675, 304_758_031, 0),
}


def validate(bases, previews):
    check([p.name for p, _ in bases] == [space.MIXED, space.GROW, space.RESPONSE, space.ROUTE]
          and bases[-1] == (route_plan.TARGET.absolute(), route_plan.LAUNCH)
          and set(previews) == set(SOURCES), 'Changed Reach staging bases or eligible studies')
    total = 0
    for name, (plan, _, _, _, count, size, seed) in SOURCES.items():
        row = previews[name]
        slots = {str(i): dict(files=count, bytes=size, missing=0) for i in (0, 1)}
        if seed:
            check(all(k != plan.LAUNCH for _, k in bases), 'Cannot remove a staging base')
            slots['inputs'] = dict(files=1, bytes=seed, missing=0)
        check(row['launch'] == plan.LAUNCH and row['committed'] is False and row['seed'] is bool(seed)
              and row['slots'] == slots and row['total_bytes'] == 2*size+seed,
              'Changed Reach input inventory')
        total += row['total_bytes']
    return total


def historical(devices):
    paths, folders = [], {}
    for name, (plan, attempt, selected, report, *_) in SOURCES.items():
        prior = folders[name] = plan.TARGET.absolute()/attempt
        proof = prior/f'{name}.verified.json'
        check(d.digest(closed._regular(prior/'selection.json')) == selected
              and d.digest(closed._regular(prior/'claimed.json')) == space.shared_failed.PINS['claimed.json']
              and d.digest(closed._regular(proof)) == report
              and owner._read(prior/'deployed.json') == dict(key=plan.LAUNCH, devices=devices, attempt=attempt),
              'Changed historical deployment')
        paths.extend(prior/k for k in ('selection.json', 'claimed.json', 'deployed.json', 'campaign.log',
                                       'outbox/uploads.json', proof.name))
        paths.extend(prior.parent/k for k in ('inputs.tar.gz', 'jobs.json', 'lanes.json', 'files.json'))
        paths.extend(prior/(job+'.tar.gz') for job in plan.SEEDS)
    return folders, paths


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    guard()
    check(key == reach.plan.LAUNCH and folder.parent == Path('.neural', space.REACH).absolute(),
          'Wrong successor')
    proof, _ = reach.contract(folder, receipt, lease['id'], after)
    bases = follow.staging_bases(folder, receipt, lease['id'], after)
    previous, paths = historical(devices)
    paths.extend((folder/'selection.json', folder/'claimed.json', after/'selection.json', proof))
    complete = folder/'retired-inputs.json'
    pending = folder/'retire-inputs.preview.json'
    staging = [folder/p for p in ('deployed.json', 'staging.json')]

    def record():
        previews = owner._read(pending)
        validate(bases, previews)
        return dict(launch=key, devices=devices, files={str(p): d.digest(p) for p in [*paths, pending]},
                    committed={k: dict(v, committed=True) for k, v in previews.items()})

    if os.path.lexists(complete) or any(map(os.path.lexists, staging)):
        check(owner._read(complete) == record(), 'Changed Reach input receipts')
        return
    follow.unstarted(folder, key, after)
    token = owner._read(receipt.with_suffix('.stream'))
    check(not os.path.lexists(pending) and token['lease'] == lease and
          follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False) == token['campaign'],
          'Inspect interrupted Reach input retirement')
    stamps = {p: retire_tapes._stamp(p) for p in paths}

    def verify():
        guard()
        owner._owner(receipt, token, folder)
        check(not os.path.lexists(complete) and all(retire_tapes._stamp(p) == t for p, t in stamps.items())
              and ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices and d.v.watching(receipt),
              'Changed predecessor, worker or owner')
        guard()

    verify()
    budget.reserve(4_194_304)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    calls = {}
    for name, (plan, *_, seed) in SOURCES.items():
        archive = d.archives(plan.TARGET.name, secret)['scratch']
        check(archive.bucket == closed.BUCKET, 'Unexpected storage')
        calls[name] = partial(retire_sequence.closed_inputs, ssh, previous[name], plan.LAUNCH, archive,
                              seed=bool(seed), guard=verify)
    previews = {name: action() for name, action in calls.items()}
    eligible = validate(bases, previews)
    free = int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
    check(free+eligible >= space.LIVE_BYTES+space.upload_limit(space.REACH), 'Insufficient eligible duplicates')
    verify()
    _save(pending, previews)
    stamps[pending] = retire_tapes._stamp(pending)
    expected = record()
    for name, action in calls.items():
        verify()
        budget.reserve(0)
        check(action(preview=previews[name]) == expected['committed'][name], 'Changed removal receipt')
    verify()
    check(expected == record(), 'Changed retirement evidence')
    _save(complete, expected)
    print('Verified retired private copies and expired seed', eligible, 'bytes', flush=True)
