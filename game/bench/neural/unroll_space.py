"""E1278. Retire only the unscored E1276 weights on a verified negative screen.

The four delta bases and every launch input remain in place. The window
protocol retains initial weights, markers and both learners at 16, 20, 40.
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
import sequence_plan as source
import sequence_space as prior
from shared_space import _save
from span_window import _bind
from stitch_space import records
import stream_follow as follow
from stream_follow import check, d
import stream_space as space


BASES = (source, *prior.BASES[:3])
# Same two 40-round lanes and physical retention as Stitch.
validate = _bind(ascent_space.validate, source=source,
                 check=lambda ok, _: check(ok, 'Changed Sequence intermediate retirement'))


def check_bases(bases):
    check(bases == [(p.TARGET.absolute(), p.LAUNCH) for p in BASES]
          and [p.name for p, _ in bases] == [space.SEQUENCE, space.ASCENT, space.STITCH, space.REACH],
          'Changed Unroll staging bases')


def previous_cleanup(after):
    """Sequence may have had to retire Ascent tape copies. Never repeat that action."""
    receipts = [after/f'ascent-tapes.{name}.json' for name in ('preview', 'done')]
    if not any(map(os.path.lexists, receipts)):
        return []
    check(all(map(os.path.lexists, receipts)), 'Inspect interrupted Ascent cleanup')
    ascent = prior.source.TARGET.absolute()/prior.pilot.ATTEMPT
    preview, done = map(_read, receipts)
    prior.validate(preview, {name: d.digest(_regular(ascent/name)) for name in
                             ('ascent.verified.json', 'selection.json', 'deployed.json')})
    check(done == dict(preview, committed=True), 'Changed Ascent cleanup receipt')
    return receipts


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    import unroll_follow as pilot

    guard()
    check(folder.parent == Path('.neural', space.UNROLL).absolute() == pilot.plan.TARGET.absolute()
          and key and key == pilot.plan.LAUNCH and after == source.TARGET.absolute()/pilot.ATTEMPT
          and lease['id'] == space.shared_failed.INSTANCE and lease['gpus'] == len(set(devices)) == len(devices) == 2,
          'Wrong Unroll successor or Sequence assignment')
    proof, reader = pilot.contract(folder, receipt, lease['id'], after)
    token = _read(receipt.with_suffix('.stream'))
    check(token['lease'] == lease and token['claimed'] == str(folder/'claimed.json')
          and token['campaign'] == d.digest(_regular(folder/'selection.json'))
          and token['sha256'] == d.digest(_regular(folder/'claimed.json')) == d.digest(_regular(after/'claimed.json'))
          == space.shared_failed.PINS['claimed.json']
          and d.digest(_regular(after/'selection.json')) == pilot.SELECTION
          and _read(after/'deployed.json') == dict(key=source.LAUNCH, devices=devices, attempt=after.name),
          'Changed Unroll claim or Sequence deployment')
    check(proof == after/'sequence.verified.json', 'Wrong Sequence evidence')
    check(space.LIVE_BYTES >= 7_000_000_000 and space.upload_limit(space.UNROLL) == 2_000_000_000,
          'Changed Unroll reserve')
    bases = follow.staging_bases(folder, receipt, lease['id'], after)
    check_bases(bases)
    paths = [folder/'selection.json', folder/'claimed.json', proof, after/'load.jsonl',
             after.parent/'origins.json', *records(source, after), *previous_cleanup(after)]
    # records covers Sequence. Keep the other launch inputs stable through
    # both remote readbacks, including the oldest delta base (Reach).
    for root, _ in [(folder.parent, key), *bases[1:]]:
        paths.extend(root/name for name in ('inputs.tar.gz', 'jobs.json', 'lanes.json', 'files.json', 'origins.json'))
    intent, done = (after/f'retire-window.{s}.json' for s in ('intent', 'done'))
    complete = folder/'retired-sequence.json'
    staging = [folder/k for k in ('staging.json', 'deployed.json')]

    def record():
        size = validate(_read(intent), _read(done))
        return dict(launch=key, devices=devices, bytes=size,
                    files={str(p): d.digest(_regular(p)) for p in [*paths, intent, done]})

    receipts = (intent, done, complete)
    if any(map(os.path.lexists, (*receipts, *staging))):
        check(all(map(os.path.lexists, receipts)) and _read(complete) == record(),
              'Inspect incomplete or changed Sequence retirement receipts')
        return
    follow.unstarted(folder, key, after)
    check(follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False)
          == token['campaign'], 'Wrong Unroll claim')
    stamps = {p: retire_tapes._stamp(_regular(p)) for p in paths}

    def verify():
        guard()
        owner._owner(receipt, token, folder)
        check(not any(map(os.path.lexists, (complete, *staging)))
              and all(retire_tapes._stamp(_regular(p)) == stamp for p, stamp in stamps.items())
              and ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices and d.v.watching(receipt),
              'Changed worker, owner or Sequence handoff')
        guard()

    verify()
    pilot.decision(proof, reader)
    spec = retire_rounds.window_reader(after.parent.name).protocol()
    check(spec.launch == source.LAUNCH and (source.MID, spec.rounds) == (16, 40)
          and tuple(spec.seeds) == ('sequence-a', 'sequence-b')
          and all(not cloud_queue.span_job(job) for job in source.jobs()),
          'Changed Sequence retention or online retirement')
    budget.reserve(524288)
    free = int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
    minimum = space.LIVE_BYTES + space.upload_limit(space.UNROLL)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    store = d.archives(space.SEQUENCE, secret)['scratch']
    check(store.bucket == closed.BUCKET and store.run == space.SEQUENCE and store.lane == 'scratch',
          'Wrong Sequence archive')
    # Both passes verify terminal archives, marker commitments and idle workers.
    size = retire_rounds.handoff(ssh, after, spec, store, devices, verify,
                                 minimum_bytes=max(0, minimum-free))
    verify()
    result = record()
    check(result['bytes'] == size, 'Changed Sequence retirement size')
    _save(complete, result)
    check(_read(complete) == result, 'Incomplete Unroll retirement record')
    print('Verified Sequence unscored intermediates retired', size, flush=True)
