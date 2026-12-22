"""E1268. Retire only unscored Stitch weights after its verified handoff.

Ascent continues the four Reach optimizers. Stitch supplies the adjacent
exclusive claim, never its parents. Keep all four staging bases, all input
copies, every tape, the initial weights and updates 16, 20 and 40.
"""
import os
from pathlib import Path
import re

import closed_generations as closed
import cloud_queue
import expired_inputs as owner
import response_follow
import retire_rounds
import retire_tapes
from shared_space import _save
import stitch_plan as source
import stitch_space as prior
import stream_follow as follow
from stream_follow import check, d
import stream_space as space


BASES = (source, *prior.BASES[:3])
SUCCESSOR = 'cloud-ascent-e1268'


def check_bases(bases):
    check(bases == [(p.TARGET.absolute(), p.LAUNCH) for p in BASES]
          and [p.name for p, _ in bases] == [space.STITCH, space.REACH, space.MIXED, space.GROW],
          'Changed Ascent staging bases')


def stitch_evidence(after, receipt, lease, devices):
    """Reproduce Stitch's previous cleanup record without invoking its remover."""
    reach = prior.reach_plan.TARGET.absolute()/prior.stitch.ATTEMPT
    bases = follow.staging_bases(after, receipt, lease['id'], reach)
    _, paths = prior.evidence(devices)
    pending, complete = after/'retire-copies.preview.json', after/'retired-copies.json'
    previews = owner._read(pending)
    prior.validate(bases, previews)
    paths.extend((after/'selection.json', after/'claimed.json', reach/'reach.verified.json',
                  *prior.records(prior.reach_plan, reach), pending))
    expected = dict(launch=source.LAUNCH, devices=devices,
                    files={str(p): d.digest(closed._regular(p)) for p in paths},
                    committed={k: dict(v, committed=True) for k, v in previews.items()})
    check(owner._read(complete) == expected, 'Changed Stitch retirement')
    return [pending, complete, *prior.records(source, after)]


def validate(preview, done):
    """The exact 74 paths per worker are fixed by retire_rounds._window_targets."""
    check(preview['launch'] == source.LAUNCH and preview['seed'] is preview['committed'] is False
          and re.fullmatch('[0-9a-f]{64}', preview['token'])
          and set(preview['slots']) == {'0', '1'} and all(
              row['files'] == 74 and row['missing'] == 0 and 74*29_000_000 < row['bytes'] < 74*33_000_000
              for row in preview['slots'].values())
          and preview['total_bytes'] == sum(row['bytes'] for row in preview['slots'].values())
          and done == dict(preview, committed=True), 'Changed Stitch intermediate retirement')
    return preview['total_bytes']


def _already_retired(intent, done, complete, staging, record):
    """After any dispatch or staging evidence, never invoke handoff a second time."""
    receipts = (intent, done, complete)
    if not any(map(os.path.lexists, (*receipts, *staging))):
        return False
    check(all(map(os.path.lexists, receipts)) and owner._read(complete) == record(),
          'Inspect incomplete or changed Stitch retirement receipts')
    return True


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    import ascent_follow as ascent
    guard()
    check(folder.parent == Path('.neural', SUCCESSOR).absolute() == ascent.plan.TARGET.absolute()
          and key == ascent.plan.LAUNCH and after == source.TARGET.absolute()/ascent.ATTEMPT
          and len(set(devices)) == len(devices) == 2, 'Wrong Ascent successor or Stitch assignment')
    proof, reader = ascent.contract(folder, receipt, lease['id'], after)
    check(proof == after/'stitch.verified.json'
          and d.digest(closed._regular(after/'selection.json')) == ascent.SELECTION
          and d.digest(closed._regular(folder/'claimed.json')) == d.digest(closed._regular(after/'claimed.json'))
          == space.shared_failed.PINS['claimed.json']
          and owner._read(after/'deployed.json') == dict(key=source.LAUNCH, devices=devices, attempt=after.name),
          'Changed Stitch handoff')
    check_bases(follow.staging_bases(folder, receipt, lease['id'], after))
    paths = [folder/'selection.json', folder/'claimed.json', proof,
             *stitch_evidence(after, receipt, lease, devices)]
    intent, done = (after/f'retire-window.{s}.json' for s in ('intent', 'done'))
    complete = folder/'retired-stitch.json'
    staging = [folder/k for k in ('staging.json', 'deployed.json')]

    def record():
        size = validate(owner._read(intent), owner._read(done))
        return dict(launch=key, devices=devices, bytes=size,
                    files={str(p): d.digest(closed._regular(p)) for p in [*paths, intent, done]})

    if _already_retired(intent, done, complete, staging, record):
        return
    follow.unstarted(folder, key, after)
    token = owner._read(receipt.with_suffix('.stream'))
    check(token['lease'] == lease and token['campaign'] ==
          follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False),
          'Wrong Ascent claim')
    stamps = {p: retire_tapes._stamp(closed._regular(p)) for p in paths}

    def verify():
        guard()
        owner._owner(receipt, token, folder)
        check(not any(map(os.path.lexists, (complete, *staging)))
              and all(retire_tapes._stamp(closed._regular(p)) == stamp for p, stamp in stamps.items())
              and ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices and d.v.watching(receipt),
              'Changed worker, owner or closed experiment')
        guard()

    verify()
    response_follow.verify_prior(proof, reader)
    spec = retire_rounds.window_reader(after.parent.name).protocol()
    check(spec.launch == source.LAUNCH and (source.MID, spec.rounds) == (16, 40)
          and tuple(spec.seeds) == ('stitch-a', 'stitch-b')
          and all(not cloud_queue.span_job(job) for job in source.jobs()),
          'Changed Stitch retention or online retirement')
    minimum = space.LIVE_BYTES + space.upload_limit(SUCCESSOR)
    check(minimum >= 9_000_000_000, 'Reduced workspace reserve')
    budget.reserve(524288)
    free = int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
    secret, = d.credentials(tools, ['r2-checkpoints'])
    store = d.archives(source.TARGET.name, secret)['scratch']
    check(store.bucket == closed.BUCKET and store.run == source.TARGET.name and store.lane == 'scratch',
          'Wrong Stitch archive')
    # Both R2 readbacks, marker commitments, idle checks, protected
    # weights, preview and exact token reuse are enforced by handoff.
    size = retire_rounds.handoff(ssh, after, spec, store, devices, verify,
                                 minimum_bytes=max(0, minimum-free))
    verify()
    result = record()
    check(result['bytes'] == size, 'Changed Stitch retirement size')
    _save(complete, result)
    check(owner._read(complete) == result, 'Incomplete Ascent retirement record')
    print('Verified Stitch unscored intermediates retired', size, flush=True)
