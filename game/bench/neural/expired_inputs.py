"""Reclaim verified E721 and E763 input copies on the original supervised worker.

From game/ use python -IB bench/neural/expired_inputs.py for local inventory.
Add --run --receipt LEASE --ssm-tools DIR during deployed E815 for E721 alone.
Call release() under the next owner's locks BEFORE staging for the expired E763
base. Never acquire the live stream or open its changing checkpoint files.
"""
import argparse
from contextlib import contextmanager, ExitStack
from functools import partial
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_cost_space
import async_snapshot
import interaction_plan
from rated_traffic import QuotedBudget
import retire_inputs
import retire_sequence as closed
from retire_tapes import _stamp
import shared_failed as failed
import shared_failed_space
import shared_retry_plan as retry
from shared_space import _save
import stream_follow as follow
from stream_follow import check, d


ACTIVE = interaction_plan.TARGET/'attempt-28cc92b4cda2459dbc566acc61a90ecc'
ANCHOR = 'a095d1e337038c4066dcc1139d14cf0160a08bcbb7eeb2aad81f38961a4672f8'
E721_SCOPE = '092e10dee02f0f7a3f44829acef61b44463dfe2c53709ace12546fd792d357ac'
E763_REPORT = 'ca1a2172e41e9878383c941930513f5e3296dbb9098373ff225690567b586aec'
RECEIPTS = Path('.neural/expired-inputs-e815')
FAILED_SLOTS = {k: dict(files=641, missing=2, bytes=106_652_835) for k in ('0', '1')}
FAILED_SLOTS['inputs'] = dict(files=1, missing=0, bytes=134_592_681)
RETRY_SLOTS = {k: dict(files=0, missing=643, bytes=0) for k in ('0', '1')}
RETRY_SLOTS['inputs'] = dict(files=1, missing=0, bytes=134_592_825)


def _read(path):
    check(failed.regular(path), 'Unsafe local evidence')
    return json.loads(closed._file(path))


def history():
    """Bind all six selections to E815, including every intervening launch."""
    root = Path('.neural').absolute()
    folder, pin = ACTIVE.absolute(), ANCHOR
    chain = []
    for name in ('interaction-e815', 'cost-e803', 'balance-e786', 'mechanics-e770',
                 'shared-e763', 'shared-e721'):
        path = folder/'selection.json'
        check(folder.parent == root/('cloud-'+name) and re.fullmatch('attempt-[a-f0-9]{32}', folder.name)
              and not os.path.lexists(folder/'sequence.json') and d.digest(path) == pin,
              'Changed E815 lineage')
        row = _read(path)
        previous = row.pop('after')
        check(row == dict(lease=failed.LEASE, project=folder.parent.name, attempt=folder.name,
                          plan=row['plan']), 'Changed original selection')
        chain.append((folder, row['plan']))
        folder, pin = root/previous['project']/previous['attempt'], previous['sha256']
    chain.reverse()
    check(chain[0] == (failed.FAILED.absolute(), failed.PLAN)
          and chain[1][1] == retry.LAUNCH and chain[-1][1] == interaction_plan.LAUNCH,
          'Changed shared launches')
    return chain


def _failed_scope():
    """Match both rejected exits and logs and the one surviving dense checkpoint."""
    past, evidence = failed.FAILED.absolute(), failed.EVIDENCE.absolute()
    check(failed.captured(past), 'Changed E721 capture')
    lanes, files, archive = retire_inputs._inputs(past.parent, failed.PLAN)
    check(lanes == [['shared-a'], ['shared-b']] and len(files) == 642, 'Unexpected failed inputs')
    records = []
    for slot, (name,) in enumerate(lanes):
        failed.failure(closed._file(evidence/(name+'.log')))
        for path in [f'reports/{name}.exit', f'reports/{name}.log'] + (
                [] if slot else [failed.MARKER, failed.WEIGHT]):
            records.append((d.directory_for(failed.PLAN, str(slot)), path, d.digest(evidence/Path(path).name)))
    check(failed.marker_pin(closed._file(evidence/'0000.ready.json')) == d.digest(evidence/'0000.pt'),
          'Changed E721 dense update')
    keep = shared_failed_space.protected(records, evidence)
    scope = [failed.PLAN, lanes, files, archive, True]
    check(sha256(async_snapshot._encode([*scope, keep])).hexdigest() == E721_SCOPE,
          'Changed E721 worker allowlist')
    return scope, keep


def _retry_proof(chain):
    past, later = chain[1][0], chain[2][0]
    report = past/'shared.verified.json'
    check(d.digest(report) == E763_REPORT, 'Changed E763 terminal report')
    for slot, row in enumerate(_read(report)['devices']):
        check(row['slot'] == slot and row['job'] == ('shared-a', 'shared-b')[slot]
              and d.digest(past/(row['job']+'.tar.gz')) == row['archive'], 'Changed E763 archive')
    for suffix, pin in [('preview', '2dbcbd84a9ef5f43de2f4127eeb45d2fefe35b1e52d1032eabb68eafddb3fa4b'),
                        ('done', 'd97216776e09374d4e58ed46d2febe9e662d5a5c5c22c854f5899b8eb317458e')]:
        path = later/f'cloud-shared-e763.inputs.{suffix}.json'
        check(failed.regular(path) and d.digest(path) == pin, 'Changed prior E763 input retirement')


def _failed(ssh, store, guard, preview=None):
    past = failed.FAILED.absolute()
    guard()
    with ExitStack() as locks:
        for path in (past, past/'outbox'):
            check(failed.regular(path/'uploads.lock'), 'Missing E721 lock')
            locks.enter_context(async_snapshot._claim(path))
        scope, keep = _failed_scope()
        check(E721_SCOPE in retire_inputs._WORKER and store.run == past.parent.name and store.lane == 'scratch',
              'Missing E721 worker pin or incorrect store')
        groups = closed.jobs_for(past.parent, failed.PLAN, past, store)
        jobs = [job for job, in groups]
        check([job.name for job in jobs] == ['shared-a', 'shared-b'], 'Unexpected failed jobs')

        def dispatch(token=None):
            cmd = retire_inputs._command([*scope, token, keep])
            guard()
            failed.drained(jobs)
            for job in jobs:
                failed.stopped(ssh, job)
            check(failed.captured(past), 'Changed failure evidence')
            guard()
            return retire_inputs._execute(ssh, cmd, failed.PLAN, True, token)

        current = dispatch()
        _inventory(current, failed.PLAN, FAILED_SLOTS)
        if preview is None:
            return current
        check(current == preview, 'Changed E721 preview')
        done = dispatch(preview['token'])
        remaining = dispatch()
        check(done == dict(current, committed=True) and remaining['total_bytes'] == 0
              and remaining['slots'] == {k: dict(files=0, bytes=0, missing=643 if k != 'inputs' else 1)
                                         for k in FAILED_SLOTS}, 'Incomplete E721 readback')
        return done


def _inventory(row, key, slots):
    check(row['launch'] == key and row['seed'] is True and row['committed'] is False
          and re.fullmatch('[a-f0-9]{64}', row['token']) and row['slots'] == slots
          and row['total_bytes'] == sum(s['bytes'] for s in slots.values()), 'Unexpected expired inputs')


def _apply(name, key, slots, call, guard):
    apply_verified(name, lambda row: _inventory(row, key, slots), call, guard)


def apply_verified(name, validate, call, guard):
    """Refuse an interrupted retirement. Never issue a second removal for a completed pair."""
    check(re.fullmatch('[a-z0-9-]+([.]workloads)?', name), 'Unsafe retirement label')
    paths = [RECEIPTS.absolute()/f'{name}.{suffix}.json' for suffix in ('preview', 'done')]
    if any(map(os.path.lexists, paths)):
        check(all(map(failed.regular, paths)), 'Inspect partial retirement before retrying')
        preview, done = map(_read, paths)
        validate(preview)
        check(done == dict(preview, committed=True), 'Different retirement receipts')
        return
    guard()
    preview = call()
    validate(preview)
    _save(paths[0], preview)
    guard()
    check(_read(paths[0]) == preview, 'Changed saved inventory')
    done = call(preview=preview)
    check(done == dict(preview, committed=True), 'Unexpected retirement receipt')
    _save(paths[1], done)
    print('Retired', name, done['total_bytes'], 'bytes', flush=True)


def _eligible(receipt, token, devices, chain, folder, key, after):
    active, launch = chain[-1]
    if folder == active:
        check(key == launch and after == chain[-2][0], 'Wrong E815 owner')
        candidates = chain
    else:
        check(after == active and folder.resolve(strict=True) == folder
              and not any(os.path.lexists(folder/k) for k in ('sequence.json', 'staging.json', 'deployed.json')),
              'Expected an unstaged direct successor')
        candidates = [*chain, (folder, key)]
    bases = follow.staging_bases(folder, receipt, failed.INSTANCE, after)
    check(bases == [(p.parent, k) for p, k in reversed(candidates[-5:-1])], 'Changed protected bases')
    check(Path(token['claimed']) == folder/'claimed.json' and len(set(devices)) == len(devices) == 2
          and len({p.parent for p, _ in candidates}) == len({k for _, k in candidates}) == len(candidates),
          'Unexpected owner or reused deployment')
    for past, prior in chain:
        check(_read(past/'deployed.json') == dict(key=prior, devices=devices, attempt=past.name)
              and d.digest(past/'claimed.json') == failed.PINS['claimed.json'], 'Changed deployment')
    return [k for past, k in chain[:2] if (past.parent, k) not in bases]


def _owner(receipt, token, folder):
    failed.guard(receipt, token)
    claim = folder/'claimed.json'
    check(failed.regular(receipt) and failed.regular(claim) and failed.regular(receipt.with_suffix('.stream'))
          and token['claimed'] == str(claim) and token['sha256'] == d.digest(claim) == failed.PINS['claimed.json']
          and _read(receipt.with_suffix('.owner')) == dict(claimed=str(claim), sha256=token['sha256'])
          and d.v.project_deadline(receipt, token['lease']) > time.time()+420,
          'Changed retirement owner or insufficient lease')
    check(d.digest(folder/'selection.json') == token['campaign']
          and not os.path.lexists(folder/'sequence.json')
          and (folder == ACTIVE.absolute() or not any(os.path.lexists(folder/k)
                                                       for k in ('staging.json', 'deployed.json'))),
          'Changed stream selection or staging')


@contextmanager
def sidecar(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget, *, reserve):
    """Hold the receipt lock and keep checking the active owner during historical retirement."""
    guard()
    token = _read(receipt.with_suffix('.stream'))
    check(lease == token['lease'], 'Changed retirement lease')
    args = receipt, token, folder
    _owner(*args)
    chain = history()
    active, launch = chain[-1]
    # Rechecking pin_sequence + staging_bases on every SSH command rereads
    # ~940 MB of immutable packages. Validate once, then track those files.
    paths = [p/name for p, _ in chain for name in ('deployed.json', 'claimed.json', 'selection.json')]
    paths.extend(p.parent/name for p, _ in [*chain, (folder, key)]
                 for name in ('jobs.json', 'lanes.json', 'inputs.tar.gz'))
    paths.extend((active/after_cost_space.COMPLETE, folder/'selection.json'))
    stamps = {p: _stamp(p) for p in paths}
    check(follow.pin_sequence([(folder, key, after)], receipt, failed.INSTANCE, write=False)
          == token['campaign'], 'Unpinned successor')
    check(_read(active/after_cost_space.COMPLETE) ==
          after_cost_space._proof(active, launch, chain[-2][0], devices), 'Incomplete E815 admission')
    eligible = _eligible(receipt, token, devices, chain, folder, key, after)

    def verify():
        guard()
        _owner(*args)
        check(all(_stamp(p) == stamp for p, stamp in stamps.items())
              and all(not os.path.lexists(p/'sequence.json') for p, _ in chain)
              and ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices, 'Changed retirement scope or host')
        guard()

    proof = RECEIPTS.absolute()
    proof.mkdir(exist_ok=True)
    check(proof.resolve(strict=True) == proof and
          (not os.path.lexists(proof/'uploads.lock') or failed.regular(proof/'uploads.lock')),
          'Unsafe retirement receipts')
    with async_snapshot._claim(proof):
        budget.reserve(reserve)
        verify()
        secret, = d.credentials(tools, ['r2-checkpoints'])
        yield chain, eligible, verify, secret


def release(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    """For an already deployed E815, or its direct successor under the handoff locks."""
    with sidecar(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget,
                 reserve=4_194_304) as (chain, eligible, verify, secret):
        for past, prior in chain[:2]:
            if prior not in eligible:
                continue
            store = d.archives(past.parent.name, secret)['scratch']
            if prior == failed.PLAN:
                slots, call = FAILED_SLOTS, partial(_failed, ssh, store, verify)
            else:
                _retry_proof(chain)
                slots = RETRY_SLOTS
                call = partial(closed.closed_inputs, ssh, past, prior, store, seed=True, guard=verify)
            budget.reserve(0)
            _apply(past.parent.name, prior, slots, call, verify)
        verify()
        return int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))


def run(chain, receipt, tools, *, operation=release):
    folder, key = chain[-1]
    after = chain[-2][0]
    token = _read(receipt.with_suffix('.stream'))
    guard = partial(_owner, receipt, token, folder)
    guard()
    devices = _read(folder/'deployed.json')['devices']
    check(folder == ACTIVE.absolute() and key == interaction_plan.LAUNCH, 'Expected deployed E815')
    lease = token['lease']
    api, = d.credentials(tools, ['vast-api-key'])
    vast = d.v.Vast(api)
    d.lease.check(vast, receipt, lease)
    budget = QuotedBudget(receipt, vast, lease, guard)
    budget.reserve(0)
    with d.v.connect(vast, lease, receipt, reconnect=True, fingerprint=token['host']) as ssh:
        return operation(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--run', action='store_true')
    parser.add_argument('--receipt', type=Path)
    parser.add_argument('--ssm-tools', type=Path)
    args = parser.parse_args()
    chain = history()
    _failed_scope()
    _retry_proof(chain)
    print('Verified original local E721 and E763 evidence. Worker presence is checked separately.', flush=True)
    if args.run:
        check(args.receipt and args.ssm_tools, 'Need explicit lease and operator tools')
        print('Worker free bytes', run(chain, args.receipt.absolute(), args.ssm_tools.resolve(strict=True)))
