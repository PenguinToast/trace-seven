"""E1522. Release only Summit and Unroll shared staging archives under Advance.

Use --receipt LEASE for local verification from the operator game/ directory.
Add --ssm-tools SSM for a verified preview. Add --commit to apply.
"""
from argparse import ArgumentParser
from functools import partial
from pathlib import Path
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import advance_plan
import fork_expired as prior
from fork_expired import QuotedBudget, _bind, _read, check, d, expired_inputs, reserve, retire_inputs, retire_sequence, space
import fork_plan
import voyage_parents as live


# Each entry binds the shared archive, its logical bytes and the number
# of private package members that must already be absent on each device.
PACKAGES = {
    space.SUMMIT: ('391e4213eb6a488068241504e5c0108f736528446f49c1ef6df573a93c21c0c1', 204_939_038, 664),
    space.UNROLL: ('b3ed90359e6be72201b4c362149e256626b5341901dd23709b896bc58033fbf6', 146_384_828, 667),
}
REPORTS = {name: reserve.REPORTS[name] for name in PACKAGES}
OWNERS = {space.ADVANCE: live.SELECTION}
owner = _bind(reserve.schedules.active, OWNERS=OWNERS)


def check_bases(bases):
    expected = [(fork_plan.TARGETS[i].absolute(), fork_plan.PINS[i][1]) for i in (1, 0)]
    expected += [(p.TARGET.absolute(), p.LAUNCH) for p in reserve.space_check.BASES[:2]]
    check(bases == expected and [p.name for p, _ in bases] == [
        *reversed(space.PLANNING), space.TRAVERSE, space.OUTLOOK], 'Changed Advance staging bases')


# Reuse the E1396 selection, terminal report, device and expiry checks.
scope = SimpleNamespace(CHAIN=_bind(reserve.schedules.assignments, OWNERS=OWNERS),
                        READER=reserve.READER, space_check=SimpleNamespace(check_bases=check_bases))
history = _bind(prior.history, reserve=scope, EXPIRED=tuple(PACKAGES), REPORTS=REPORTS)


def inventory(sources):
    check([name for name, _, _ in sources] == list(PACKAGES), 'Unexpected expired studies')
    for name, path, key in sources:
        digest, size, count = PACKAGES[name]
        package = path.parent/'inputs.tar.gz'
        _, allowed, checksum = retire_inputs._inputs(path.parent, key)
        check(path.parent.name == name and checksum == digest == d.digest(package)
              and package.stat().st_size == size and len(allowed) == count, 'Changed staging package')
        report = path/(name.split('-')[1]+'.verified.json')
        check(d.digest(report) == REPORTS[name], 'Changed terminal report')
        for row in _read(report)['devices']:
            check(d.digest(path/(row['job']+'.tar.gz')) == row['archive'], 'Changed terminal archive')
        print('Verified locally', name, size, flush=True)


def release(ssh, sources, secret, guard, evidence, commit):
    # Check both terminal pairs on R2 and both worker inventories before
    # the first deletion. closed_inputs repeats the checks under both
    # archive locks and verifies absence after each committed transaction.
    check([name for name, _, _ in sources] == list(PACKAGES), 'Unexpected expired studies')
    pending = []
    for name, path, key in sources:
        guard()
        _, size, count = PACKAGES[name]
        store = d.archives(name, secret)['scratch']
        check(store.run == name and store.lane == 'scratch'
              and store.bucket == reserve.summit_reclaim.BUCKET, 'Unexpected checkpoint store')
        call = partial(retire_sequence.closed_inputs, ssh, path, key, store, seed=True, guard=guard)
        verify = partial(prior.validate, key=key, count=count, size=size)
        row = call()
        verify(row)
        pending.append((name, call, row))
        print('Verified expired staging archive', name, row['total_bytes'], flush=True)
    if commit:
        guard()
        evidence.mkdir(exist_ok=True)
        check(evidence.resolve(strict=True) == evidence and not any(evidence.iterdir()),
              'Inspect existing Advance retirement receipts')
        apply = _bind(expired_inputs.apply_verified, RECEIPTS=evidence)
        for name, call, row in pending:
            def unchanged(current):
                check(current == row, 'Changed staging preview')
            apply(name, unchanged, call, guard)
            check(_read(evidence/(name+'.done.json')) == dict(row, committed=True),
                  'Changed retirement receipt')


def run(receipt, tools=None, commit=False):
    check(not commit or tools is not None, 'Missing operator tools')
    token = _read(receipt.with_suffix('.stream'))
    lease = token['lease']
    folder = advance_plan.TARGET.absolute()/live.ATTEMPT
    deployment = _read(folder/'deployed.json')
    devices = deployment['devices']

    def active():
        owner(receipt, token, folder)
        check(Path(token['claimed']) == folder/'claimed.json' and folder.resolve(strict=True) == folder
              and len(devices) == len(set(devices)) == 2 and live.LAUNCH == advance_plan.LAUNCH
              and _read(folder/'deployed.json') == dict(attempt=folder.name, key=live.LAUNCH, devices=devices),
              'Changed Advance deployment')

    active()
    sources = list(history(receipt, token, folder, devices))
    inventory(sources)
    active()
    if tools is None:
        return
    evidence = folder.parent.parent/('expired-e1522-'+folder.name)
    check(evidence.resolve() == evidence, 'Unexpected receipt directory')
    api, secret = d.credentials(tools, ['vast-api-key', 'r2-checkpoints'])
    vast = d.v.Vast(api)
    d.lease.check(vast, receipt, lease)
    QuotedBudget(receipt, vast, lease, active).reserve(4_194_304)
    with d.v.connect(vast, lease, receipt, reconnect=True, fingerprint=token['host']) as ssh:
        def guard():
            active()
            check(ssh.get_transport().get_remote_server_key().fingerprint == token['host']
                  and d.devices(ssh, lease['gpu']) == devices, 'Changed host or devices')

        guard()
        release(ssh, sources, secret, guard, evidence, commit)
        guard()
        print('Worker free bytes', d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--receipt', required=True, type=Path)
    cli.add_argument('--ssm-tools', type=Path)
    cli.add_argument('--commit', action='store_true')
    args = cli.parse_args()
    run(args.receipt.absolute(), args.ssm_tools, args.commit)
