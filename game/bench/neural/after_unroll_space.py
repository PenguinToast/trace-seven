"""E1314. Preserve the Cadence and Sequence handoff evidence before Summit.

Ascent still provides every optimizer. Unroll is the most recent staging
base and the only study whose intermediate worker copies may be retired.
"""
import os

import after_cadence_space as prior
from closed_generations import _regular
from expired_inputs import _read
from stitch_space import records
from stream_follow import check, d
import stream_space as space
import summit_space as summit


BASES = (summit.source, *prior.BASES[:3])


def check_bases(bases):
    check(bases == [(p.TARGET.absolute(), p.LAUNCH) for p in BASES]
          and [p.name for p, _ in bases] == [space.UNROLL, space.CADENCE, space.SEQUENCE, space.ASCENT],
          'Changed Summit staging bases after Cadence')


def previous_cleanup(after, devices):
    """Rebuild E1306's Cadence receipt, including the older Stitch and Reach inputs."""
    import after_cadence

    cadence = prior.source.TARGET.absolute()/after_cadence.ATTEMPT
    intent, done = (cadence/f'retire-window.{s}.json' for s in ('intent', 'done'))
    complete = after/'retired-cadence.json'
    check(all(map(os.path.lexists, (intent, done, complete))), 'Inspect incomplete Cadence retirement')
    paths = {*prior.previous_cleanup(cadence, devices), *records(prior.source, cadence),
             cadence/'cadence.verified.json', cadence/'load.jsonl', after/'selection.json', after/'claimed.json',
             *(after.parent/name for name in summit.PACKAGE), intent, done}
    size = prior.validate(_read(intent), _read(done))
    files = {str(p): d.digest(_regular(p)) for p in sorted(paths)}
    check(files[str(cadence/'selection.json')] == after_cadence.SELECTION
          and _read(complete) == dict(launch=summit.source.LAUNCH, devices=devices, bytes=size, files=files),
          'Changed Cadence retirement')
    return [*paths, complete]


ASCENT_REPORT = 'b987e56a25ebade41185a202be833116315fc38a333a792297c5e162bd7f8e68'
ASCENT_BYTES = 1_108_654_748


def headroom(ssh, folder, devices, secret, verify, budget, free, minimum):
    """Use the archived Ascent tapes only on the low-space E1315 route."""
    import after_unroll
    import sequence_follow
    import sequence_space
    import unroll_reclaim

    # Both devices have 74 intermediate weights, each >29 MB by the
    # handoff validator. Measure actual space again after any cleanup.
    evidence = folder.parent.parent/('reclaim-e1315-'+after_unroll.ATTEMPT)
    if free + 148*29_000_000 >= minimum or not os.path.lexists(evidence):
        return free
    check(evidence.resolve(strict=True) == evidence, 'Unsafe preflight evidence')
    plan = sequence_space.source
    old = plan.TARGET.absolute()/sequence_follow.ATTEMPT
    source = plan.TARGET.name
    preview = _read(evidence/(source+'.preview.json'))
    unroll_reclaim.check_inventory(preview, plan.LAUNCH, unroll_reclaim.expected(plan))
    check(_read(evidence/(source+'.done.json')) == dict(preview, committed=True),
          'Incomplete Ascent private cleanup')
    pins = {name: d.digest(_regular(old/name)) for name in
            ('ascent.verified.json', 'selection.json', 'deployed.json')}
    check(pins['selection.json'] == sequence_follow.SELECTION
          and pins['ascent.verified.json'] == ASCENT_REPORT
          and _read(old/'deployed.json') == dict(key=plan.LAUNCH, devices=devices, attempt=old.name),
          'Changed Ascent evidence')
    store = d.archives(space.ASCENT, secret)['scratch']
    check(store.bucket == summit.closed.BUCKET and store.run == space.ASCENT and store.lane == 'scratch',
          'Wrong Ascent archive')
    # Do not change either the original Sequence retirement files or
    # the strictly empty Summit preflight directory.
    pending, done = (evidence/f'ascent-tapes.{s}.json' for s in ('preview', 'done'))
    check(not any(map(os.path.lexists, (pending, done))), 'Inspect earlier tape cleanup')
    verify()
    budget.reserve(4_194_304)

    def retire(**kwargs):
        return summit.retire_tapes.retire(ssh, old, plan.LAUNCH, store, devices=devices,
                                          guard=verify, report=old/'ascent.verified.json', **kwargs)

    inventory = retire()
    check(sequence_space.validate(inventory, pins) == ASCENT_BYTES and inventory['files'] == 2885,
          'Unexpected Ascent tape inventory')
    verify()
    summit._save(pending, inventory)
    verify()
    check(_read(pending) == inventory, 'Changed Ascent tape preview')
    result = retire(preview=inventory)
    verify()
    check(result == dict(inventory, committed=True), 'Different tape cleanup')
    summit._save(done, result)
    check(_read(done) == result, 'Incomplete Ascent tape receipt')
    print('Retired archived Ascent tapes', ASCENT_BYTES, flush=True)
    return int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    import after_unroll as pilot

    return summit._prepare(pilot, ssh, folder, key, after, receipt, lease, devices, tools, guard, budget,
                           headroom=headroom)
