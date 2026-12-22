"""E1315. Restore disk headroom before resuming the original Unroll claim.

Retire only the two extracted copies of four completed manifests. The
staging seeds, training outputs, evaluation data and R2 objects stay put.
Keep per-study receipts outside the strictly empty handoff directory.
"""
import argparse
from functools import partial
import json
import os
from pathlib import Path
import sys
import tarfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_cadence as op
import after_unroll
import ascent_follow
import ascent_plan
import cadence_follow
import cadence_plan
import closed_generations
import expired_inputs
from rated_traffic import QuotedBudget
import retire_inputs
import retire_sequence
import sequence_follow
import sequence_plan
from shared_space import _save
import stitch_plan
import stream_follow as follow
from stream_follow import check, d

CLOSED = ((stitch_plan, ascent_follow), (ascent_plan, sequence_follow),
          (sequence_plan, cadence_follow), (cadence_plan, op))


def expected(plan):
    root = plan.TARGET.absolute()
    _, allowed, archive = retire_inputs._inputs(root, plan.LAUNCH)
    tar = root/'inputs.tar.gz'
    check(archive == d.digest(tar) and len(allowed) > 600, 'Unexpected input archive')
    with tarfile.open(tar, 'r:gz') as bundle:
        rows = [m for m in bundle if m.name in allowed]
    check(len(rows) == len(allowed) and {m.name for m in rows if m.isfile()} == allowed.keys(),
          'Expected one regular copy of each eligible input')
    return dict(files=len(rows)+1, bytes=tar.stat().st_size+sum(m.size for m in rows), missing=0)


def check_inventory(result, launch, slot):
    check(result['launch'] == launch and result['seed'] is result['committed'] is False
          and result['slots'] == {'0': slot, '1': slot}
          and result['total_bytes'] == 2*slot['bytes'], 'Unexpected or missing private inputs')


def retire_one(path, plan, slot, retire, guard, run):
    launch = plan.LAUNCH
    pending, done = (path/(plan.TARGET.name+'.'+suffix+'.json') for suffix in ('preview', 'done'))
    guard()
    if os.path.lexists(done):
        old = expired_inputs._read(pending)
        check_inventory(old, launch, slot)
        check(expired_inputs._read(done) == dict(old, committed=True), 'Changed prior cleanup')
        check(retire()['total_bytes'] == 0, 'Copies present after cleanup')
        return
    preview = retire()
    check_inventory(preview, launch, slot)
    print('Matched private copies', plan.TARGET.name, preview['total_bytes'], flush=True)
    if not run:
        return
    guard()
    if not os.path.lexists(pending):
        _save(pending, preview)
    check(expired_inputs._read(pending) == preview, 'Changed pending input inventory')
    result = retire(preview=preview)
    guard()
    check(result == dict(preview, committed=True), 'Different cleanup')
    _save(done, result)
    check(expired_inputs._read(done) == result, 'Changed receipt')
    print('Retired', plan.TARGET.name, result['total_bytes'], flush=True)


def recover(receipt, tools, *, run=False):
    folder = op.plan.TARGET.absolute()/after_unroll.ATTEMPT
    key = op.plan.LAUNCH
    after = op.previous.plan.TARGET.absolute()/op.ATTEMPT
    receipt = receipt.resolve(strict=True)
    path = folder.parent.parent/('reclaim-e1315-'+folder.name)
    token = expired_inputs._read(receipt.with_suffix('.stream'))
    lease = token['lease']

    def guard():
        d.lease.check_stream(receipt, token)
        expired_inputs._owner(receipt, token, folder)
        follow.unstarted(folder, key, after)
        check(lease['id'] == 66660373 and token['campaign'] == after_unroll.SELECTION
              and d.digest(folder/'selection.json') == after_unroll.SELECTION
              and time.time()+60 < d.v.project_deadline(receipt, lease) and d.v.watching(receipt),
              'Changed retained worker')

    with follow._claim(folder):
        guard()
        check(follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False)
              == token['campaign'], 'Different handoff')
        op.contract(folder, receipt, lease['id'], after)
        slots = [expected(plan) for plan, _ in CLOSED]
        api, secret = d.credentials(tools, ['vast-api-key', 'r2-checkpoints'])
        vast = d.v.Vast(api)
        d.lease.check(vast, receipt, lease)
        budget = QuotedBudget(receipt, vast, lease, guard)
        budget.reserve(4_194_304)
        if run:
            path.mkdir(exist_ok=True)
            check(path.resolve(strict=True) == path, 'Unsafe evidence path')
        with d.v.connect(vast, lease, receipt, reconnect=True, fingerprint=token['host']) as ssh:
            devices = expired_inputs._read(after/'deployed.json')['devices']

            def verify():
                guard()
                check(ssh.get_transport().get_remote_server_key().fingerprint == token['host']
                      and d.devices(ssh, lease['gpu']) == devices, 'Changed host or devices')

            verify()
            for (plan, link), slot in zip(CLOSED, slots, strict=True):
                old = plan.TARGET.absolute()/link.ATTEMPT
                check(d.digest(old/'selection.json') == link.SELECTION and
                      expired_inputs._read(old/'deployed.json') ==
                      dict(key=plan.LAUNCH, devices=devices, attempt=old.name), 'Changed deployment')
                store = d.archives(plan.TARGET.name, secret)['scratch']
                check(store.bucket == closed_generations.BUCKET and store.run == plan.TARGET.name
                      and store.lane == 'scratch', 'Wrong archive')
                retire = partial(retire_sequence.closed_inputs, ssh, old, plan.LAUNCH, store,
                                 seed=False, guard=verify)
                retire_one(path, plan, slot, retire, verify, run)
            verify()
            print('Available', d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1').strip(), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--receipt', type=Path, required=True)
    cli.add_argument('--ssm-tools', dest='tools', type=Path, required=True)
    cli.add_argument('--run', action='store_true')
    recover(**vars(cli.parse_args()))
