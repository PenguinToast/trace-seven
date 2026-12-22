"""E1306. Prepare a fresh Unroll assignment after the Cadence replication.

The result determines what to investigate, never which files to retire.
Keep both archives, all launch inputs, every marker, the initial weights and
each learner's updates 16, 20 and 40. Only the Cadence pair is eligible.
"""
import os
from pathlib import Path

import ascent_space
import cadence_follow
import cadence_plan as source
import cadence_space as prior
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
import summit_space


BASES = (source, *prior.BASES[:3])
PACKAGE = summit_space.PACKAGE
# Cadence and the unused E1278 assignment both consume Sequence. Rebuild
# Cadence's actual receipt, including the Reach package outside today's
# staging set. Do not inspect the unused attempt or repeat Sequence cleanup.
previous_cleanup = _bind(summit_space.previous_cleanup, source=source, prior=prior,
                         unroll_follow=cadence_follow)
validate = _bind(ascent_space.validate, source=source,
                 check=lambda ok, _: check(ok, 'Changed Cadence intermediate retirement'))


def check_bases(bases):
    check(bases == [(p.TARGET.absolute(), p.LAUNCH) for p in BASES]
          and [p.name for p, _ in bases] == [space.CADENCE, space.SEQUENCE, space.ASCENT, space.STITCH],
          'Changed Unroll staging bases after Cadence')


def _window(plan, names):
    jobs = plan.jobs()
    check((plan.MID, plan.ROUNDS) == (16, 40) and tuple(j['name'] for j in jobs) == names
          and all(j['args'][2:4] == ['--window-curve', '40'] and not cloud_queue.span_job(j) for j in jobs),
          'Changed window or online retirement for '+plan.TARGET.name)


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    import after_cadence as pilot

    guard()
    check(folder.parent == Path('.neural', space.UNROLL).absolute() == pilot.plan.TARGET.absolute()
          and key and key == pilot.plan.LAUNCH and after == source.TARGET.absolute()/pilot.ATTEMPT
          and lease['id'] == space.shared_failed.INSTANCE and lease['gpus'] == len(set(devices)) == len(devices) == 2,
          'Wrong Unroll successor or Cadence assignment')
    proof, reader = pilot.contract(folder, receipt, lease['id'], after)
    token = _read(receipt.with_suffix('.stream'))
    check(token['lease'] == lease and token['claimed'] == str(folder/'claimed.json')
          and token['campaign'] == d.digest(_regular(folder/'selection.json'))
          and token['sha256'] == d.digest(_regular(folder/'claimed.json')) == d.digest(_regular(after/'claimed.json'))
          == space.shared_failed.PINS['claimed.json']
          and d.digest(_regular(after/'selection.json')) == pilot.SELECTION
          and _read(after/'deployed.json') == dict(key=source.LAUNCH, devices=devices, attempt=after.name),
          'Changed Unroll claim or Cadence deployment')
    check(proof == after/'cadence.verified.json', 'Wrong Cadence evidence')
    check(space.LIVE_BYTES >= 7_000_000_000 and space.upload_limit(space.UNROLL) == 2_000_000_000,
          'Changed Unroll reserve')
    _window(pilot.plan, ('unroll-a', 'unroll-b'))
    _window(source, ('cadence-a', 'cadence-b'))
    check_bases(follow.staging_bases(folder, receipt, lease['id'], after))
    paths = {*previous_cleanup(after, devices), *records(source, after), proof, after/'load.jsonl',
             folder/'selection.json', folder/'claimed.json', *(folder.parent/name for name in PACKAGE)}
    intent, done = (after/f'retire-window.{s}.json' for s in ('intent', 'done'))
    complete = folder/'retired-cadence.json'
    staging = [folder/k for k in ('staging.json', 'deployed.json')]

    def record():
        size = validate(_read(intent), _read(done))
        return dict(launch=key, devices=devices, bytes=size,
                    files={str(p): d.digest(_regular(p)) for p in [*sorted(paths), intent, done]})

    receipts = (intent, done, complete)
    if any(map(os.path.lexists, (*receipts, *staging))):
        check(all(map(os.path.lexists, receipts)) and _read(complete) == record(),
              'Inspect incomplete or changed Cadence retirement receipts')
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
              'Changed worker, owner or Cadence handoff')
        guard()

    verify()
    pilot.decision(proof, reader)
    spec = retire_rounds.window_reader(after.parent.name).protocol()
    check(spec.root == space.CADENCE and spec.launch == source.LAUNCH and spec.rounds == 40
          and tuple(spec.seeds) == ('cadence-a', 'cadence-b'), 'Changed Cadence protocol')
    budget.reserve(524288)
    free = int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
    minimum = space.LIVE_BYTES + space.upload_limit(space.UNROLL)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    store = d.archives(space.CADENCE, secret)['scratch']
    check(store.bucket == closed.BUCKET and store.run == space.CADENCE and store.lane == 'scratch',
          'Wrong Cadence archive')
    # Each dispatch rechecks the local and R2 terminal archives and the
    # marker digests. The commit uses the preview's exact worker token.
    size = retire_rounds.handoff(ssh, after, spec, store, devices, verify,
                                 minimum_bytes=max(0, minimum-free))
    verify()
    result = record()
    check(result['bytes'] == size, 'Changed Cadence retirement size')
    _save(complete, result)
    check(_read(complete) == result, 'Incomplete Unroll retirement record')
    print('Verified Cadence unscored intermediates retired', size, flush=True)
