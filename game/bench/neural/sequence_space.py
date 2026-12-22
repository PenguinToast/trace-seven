"""E1276. Preserve all four bases and every checkpoint on the Ascent handoff.

Only if the normal reservation falls short, retire copies of already
archived training tapes from the closed, fully verified predecessor.
"""
from functools import partial
import os
from pathlib import Path
import re

import closed_generations as closed
import expired_inputs as owner
import retire_tapes
from shared_space import _save
import ascent_plan as source
import ascent_results
import ascent_space as prior
from closed_generations import _regular
from expired_inputs import _read
from response_follow import verify_prior
import sequence_follow as pilot
import stream_follow as follow
from stream_follow import check, d
import stream_space as space


BASES = (source, *prior.BASES[:3])


def check_bases(bases):
    check(bases == [(p.TARGET.absolute(), p.LAUNCH) for p in BASES]
          and [root.name for root, _ in bases] == [space.ASCENT, space.STITCH, space.REACH, space.MIXED],
          'Changed Sequence staging bases')


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    """Recheck the verified predecessor under the new exclusive claim."""
    guard()
    check(folder.parent == Path('.neural', space.SEQUENCE).absolute() == pilot.plan.TARGET.absolute()
          and key and key == pilot.plan.LAUNCH and after == source.TARGET.absolute()/pilot.ATTEMPT
          and lease['id'] == space.shared_failed.INSTANCE and lease['gpus'] == len(set(devices)) == len(devices) == 2,
          'Wrong Sequence successor or Ascent assignment')
    token = _read(receipt.with_suffix('.stream'))
    check(token['lease'] == lease and token['claimed'] == str(folder/'claimed.json')
          and token['campaign'] == d.digest(_regular(folder/'selection.json'))
          and token['sha256'] == d.digest(_regular(folder/'claimed.json')) == d.digest(_regular(after/'claimed.json'))
          == space.shared_failed.PINS['claimed.json']
          and d.digest(_regular(after/'selection.json')) == pilot.SELECTION
          and _read(after/'deployed.json') == dict(key=source.LAUNCH, devices=devices, attempt=after.name),
          'Changed Sequence claim or Ascent deployment')
    # staging_bases authenticates the adjacent selection and every earlier
    # package. Reject a shortened chain before attempting any delta upload.
    check_bases(follow.staging_bases(folder, receipt, lease['id'], after))
    verify_prior(after/'ascent.verified.json', ascent_results.report)
    guard()
    check(ssh.get_transport().get_remote_server_key().fingerprint == token['host']
          and d.devices(ssh, lease['gpu']) == devices and d.v.watching(receipt),
          'Changed Sequence worker or supervision')
    check(space.LIVE_BYTES >= 7_000_000_000 and space.upload_limit(space.SEQUENCE) == 2_000_000_000,
          'Changed Sequence training or upload reserve')
    guard()

    minimum = space.LIVE_BYTES + space.upload_limit(space.SEQUENCE)
    pending, done = (folder/f'ascent-tapes.{name}.json' for name in ('preview', 'done'))
    evidence = {name: d.digest(_regular(after/name)) for name in
                ('ascent.verified.json', 'selection.json', 'deployed.json')}
    if os.path.lexists(pending) or os.path.lexists(done):
        check(os.path.lexists(pending) and os.path.lexists(done), 'Inspect interrupted Ascent cleanup')
        preview = _read(pending)
        validate(preview, evidence)
        check(_read(done) == dict(preview, committed=True), 'Changed Ascent cleanup receipt')
        return
    if any(os.path.lexists(folder/p) for p in ('staging.json', 'deployed.json')):
        return
    free = int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
    if free >= minimum:
        return

    # Only while exclusively owning the next claim and before staging.
    # Both passes check the closed operator archive, R2 and ordered markers.
    follow.unstarted(folder, key, after)
    check(follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False)
          == token['campaign'], 'Wrong Sequence claim')
    stamps = {p: retire_tapes._stamp(_regular(p)) for p in (folder/'selection.json', folder/'claimed.json',
              after/'claimed.json', *(after/name for name in evidence))}

    def verify():
        guard()
        owner._owner(receipt, token, folder)
        check(not any(os.path.lexists(folder/p) for p in ('deployed.json', 'staging.json', done.name))
              and all(retire_tapes._stamp(_regular(p)) == stamp for p, stamp in stamps.items())
              and ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.v.watching(receipt), 'Changed worker or verified Ascent handoff')
        guard()

    verify()
    budget.reserve(4_194_304)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    store = d.archives(space.ASCENT, secret)['scratch']
    check(store.bucket == closed.BUCKET and store.lane == 'scratch' and store.run == space.ASCENT,
          'Wrong Ascent archive')
    retire = partial(retire_tapes.retire, ssh, after, source.LAUNCH, store, devices=devices,
                     guard=verify, report=after/'ascent.verified.json')
    preview = retire()
    size = validate(preview, evidence)
    check(free + size >= minimum, 'Insufficient Ascent duplicates for Sequence')
    verify()
    _save(pending, preview)
    stamps[pending] = retire_tapes._stamp(pending)
    check(_read(pending) == preview, 'Changed Ascent preview')
    verify()
    budget.reserve(0)
    check(d.devices(ssh, lease['gpu']) == devices, 'Changed Ascent devices')
    result = retire(preview=preview)
    verify()
    check(result == dict(preview, committed=True), 'Incomplete Ascent cleanup')
    _save(done, result)
    check(_read(done) == result, 'Changed Ascent cleanup receipt')
    print('Verified retired Ascent tape copies', size, flush=True)


def validate(preview, evidence):
    check(preview['launch'] == source.LAUNCH and preview['committed'] is False
          and evidence.items() <= preview['proof'].items()
          and len(preview['batches']) * retire_tapes.BATCH == 240, 'Wrong closed Ascent study')
    files = size = 0
    for part in preview['batches']:
        check(part['launch'] == source.LAUNCH and part['committed'] is part['seed'] is False
              and set(part['slots']) == {'0', '1'} and re.fullmatch('[a-f0-9]{64}', part['token'])
              and part['total_bytes'] == sum(s['bytes'] for s in part['slots'].values()),
              'Unexpected Ascent inventory')
        for row in part['slots'].values():
            check(row['missing'] == 0 and row['bytes'] > 0 and 144 <= row['files'] <= 288,
                  'Incomplete Ascent tape batch')
            files += row['files']
            size += row['bytes']
    check((files, size) == (preview['files'], preview['total_bytes']), 'Wrong Ascent tape totals')
    return size
