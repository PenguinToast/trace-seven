"""E1293. Retire unscored Unroll weights only after a verified negative result.

Keep every launch input, staging base, tape, marker and initial checkpoint,
plus updates 16, 20 and 40 of each learner. Summit continues Ascent.
"""
import os
from pathlib import Path

import ascent_space
import closed_generations as closed
from closed_generations import _regular
import cloud_queue
import expired_inputs as owner
from expired_inputs import _read
import retire_rounds
import retire_tapes
from shared_space import _save
from span_window import _bind
from stitch_space import records
import stream_follow as follow
from stream_follow import check, d
import stream_space as space
import unroll_follow
import unroll_plan as source
import unroll_space as prior


BASES = (source, *prior.BASES[:3])
PACKAGE = ('inputs.tar.gz', 'jobs.json', 'lanes.json', 'files.json', 'origins.json')
validate = _bind(ascent_space.validate, source=source,
                 check=lambda ok, _: check(ok, 'Changed Unroll intermediate retirement'))


def check_bases(bases):
    check(bases == [(p.TARGET.absolute(), p.LAUNCH) for p in BASES]
          and [p.name for p, _ in bases] == [space.UNROLL, space.SEQUENCE, space.ASCENT, space.STITCH],
          'Changed Summit staging bases')


def previous_cleanup(after, devices):
    """Rebuild E1278's Sequence receipt, including its former fourth base (Reach)."""
    sequence = prior.source.TARGET.absolute()/unroll_follow.ATTEMPT
    intent, done = (sequence/f'retire-window.{s}.json' for s in ('intent', 'done'))
    complete = after/'retired-sequence.json'
    check(all(map(os.path.lexists, (intent, done, complete))), 'Inspect incomplete Sequence retirement')
    paths = [after/'selection.json', after/'claimed.json', sequence/'sequence.verified.json',
             sequence/'load.jsonl', sequence.parent/'origins.json', *records(prior.source, sequence),
             *prior.previous_cleanup(sequence), intent, done]
    for plan in (source, *prior.BASES[1:]):
        paths.extend(plan.TARGET.absolute()/name for name in PACKAGE)
    size = prior.validate(_read(intent), _read(done))
    files = {str(p): d.digest(_regular(p)) for p in paths}
    check(files[str(sequence/'selection.json')] == unroll_follow.SELECTION
          and _read(complete) == dict(launch=source.LAUNCH, devices=devices, bytes=size, files=files),
          'Changed Sequence retirement')
    return [*paths, complete]


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    import summit_follow as pilot

    return _prepare(pilot, ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)


def _prepare(pilot, ssh, folder, key, after, receipt, lease, devices, tools, guard, budget, *, headroom=None):
    guard()
    check(folder.parent == Path('.neural', space.SUMMIT).absolute() == pilot.plan.TARGET.absolute()
          and key and key == pilot.plan.LAUNCH and after == source.TARGET.absolute()/pilot.ATTEMPT
          and lease['id'] == space.shared_failed.INSTANCE and lease['gpus'] == len(set(devices)) == len(devices) == 2,
          'Wrong Summit successor or Unroll assignment')
    proof, reader = pilot.contract(folder, receipt, lease['id'], after)
    token = _read(receipt.with_suffix('.stream'))
    check(token['lease'] == lease and token['claimed'] == str(folder/'claimed.json')
          and token['campaign'] == d.digest(_regular(folder/'selection.json'))
          and token['sha256'] == d.digest(_regular(folder/'claimed.json')) == d.digest(_regular(after/'claimed.json'))
          == space.shared_failed.PINS['claimed.json']
          and d.digest(_regular(after/'selection.json')) == pilot.SELECTION
          and _read(after/'deployed.json') == dict(key=source.LAUNCH, devices=devices, attempt=after.name),
          'Changed Summit claim or Unroll deployment')
    check(proof == after/'unroll.verified.json', 'Wrong Unroll evidence')
    check(space.LIVE_BYTES >= 7_000_000_000 and space.upload_limit(space.SUMMIT) == 2_000_000_000,
          'Changed Summit reserve')
    jobs = pilot.plan.jobs()
    check((pilot.plan.MID, pilot.plan.ROUNDS) == (120, 240)
          and tuple(j['name'] for j in jobs) == ('summit-a', 'summit-b')
          and all(cloud_queue.span_job(j) for j in jobs), 'Expected online retirement on both Summit workers')
    pilot.storage.check_bases(follow.staging_bases(folder, receipt, lease['id'], after))
    # The checked Unroll receipt covers all four staging packages. Include
    # their stamps in both dispatch guards, along with the new inputs.
    paths = {*pilot.storage.previous_cleanup(after, devices), *records(source, after), proof, after/'load.jsonl',
             folder/'selection.json', folder/'claimed.json', *(folder.parent/name for name in PACKAGE)}
    intent, done = (after/f'retire-window.{s}.json' for s in ('intent', 'done'))
    complete = folder/'retired-unroll.json'
    staging = [folder/k for k in ('staging.json', 'deployed.json')]

    def record():
        size = validate(_read(intent), _read(done))
        return dict(launch=key, devices=devices, bytes=size,
                    files={str(p): d.digest(_regular(p)) for p in [*sorted(paths), intent, done]})

    receipts = (intent, done, complete)
    if any(map(os.path.lexists, (*receipts, *staging))):
        check(all(map(os.path.lexists, receipts)) and _read(complete) == record(),
              'Inspect incomplete or changed Unroll retirement receipts')
        return
    follow.unstarted(folder, key, after)
    check(follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False)
          == token['campaign'], 'Wrong Summit claim')
    stamps = {p: retire_tapes._stamp(_regular(p)) for p in paths}

    def verify():
        guard()
        owner._owner(receipt, token, folder)
        check(not any(map(os.path.lexists, (complete, *staging)))
              and all(retire_tapes._stamp(_regular(p)) == stamp for p, stamp in stamps.items())
              and ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices and d.v.watching(receipt),
              'Changed worker, owner or Unroll handoff')
        guard()

    verify()
    pilot.decision(proof, reader)
    spec = retire_rounds.window_reader(after.parent.name).protocol()
    check(spec.launch == source.LAUNCH and (source.MID, spec.rounds) == (16, 40)
          and tuple(spec.seeds) == ('unroll-a', 'unroll-b')
          and all(not cloud_queue.span_job(job) for job in source.jobs()),
          'Changed Unroll retention or online retirement')
    budget.reserve(524288)
    free = int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
    minimum = space.LIVE_BYTES + space.upload_limit(space.SUMMIT)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    store = d.archives(space.UNROLL, secret)['scratch']
    check(store.bucket == closed.BUCKET and store.run == space.UNROLL and store.lane == 'scratch',
          'Wrong Unroll archive')
    if headroom is not None:
        free = headroom(ssh, folder, devices, secret, verify, budget, free, minimum)
        verify()
    # Both passes verify terminal archives, marker commitments and idle workers.
    size = retire_rounds.handoff(ssh, after, spec, store, devices, verify,
                                 minimum_bytes=max(0, minimum-free))
    verify()
    result = record()
    check(result['bytes'] == size, 'Changed Unroll retirement size')
    _save(complete, result)
    check(_read(complete) == result, 'Incomplete Summit retirement record')
    print('Verified Unroll unscored intermediates retired', size, flush=True)
