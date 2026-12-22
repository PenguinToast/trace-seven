"""Retire only redundant shared deployment packages beyond the four usable bases.

Use fork_expired.py --receipt LEASE --ssm-tools SSM for a worker preview.
Add --commit to authenticate all terminal archives and retire expired copies.
"""
from argparse import ArgumentParser
from functools import partial
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import expired_inputs
from expired_inputs import _read
import fork_reserve as reserve
from fork_reserve import space
from rated_traffic import QuotedBudget
import retire_inputs
import retire_sequence
from span_window import _bind
import stream_follow as follow
from stream_follow import check, d


EXPIRED = (space.CADENCE, space.SEQUENCE, space.ASCENT, space.STITCH,
           space.REACH, space.GROW, space.SUSTAIN, space.SWEEP)
REPORTS = reserve.REPORTS | {k: reserve.schedules.REPORTS[k] for k in EXPIRED[-2:]}


def history(receipt, token, folder, devices):
    closed = reserve.CHAIN(folder, devices, REPORTS, reserve.READER)
    chain = []
    current = folder
    for _ in range(32):
        selection = _read(current/'selection.json')
        chain.append((current, selection['plan']))
        if current.parent.name == EXPIRED[-1]:
            break
        after = selection['after']
        check(re.fullmatch('cloud-[a-z0-9-]+', after['project']) and
              re.fullmatch('attempt-[0-9a-f]{32}', after['attempt']), 'Unexpected predecessor')
        current = folder.parent.parent/after['project']/after['attempt']
        check(current.resolve(strict=True) == current and d.digest(current/'selection.json') == after['sha256'],
              'Changed predecessor')
    bases = follow.staging_bases(folder, receipt, token['lease']['id'], chain[1][0])
    reserve.space_check.check_bases(bases)
    eligible = {p.parent.name: (p, key) for p, key, expired in
                retire_sequence.linear_inputs(receipt, token, devices, list(reversed(chain))) if expired}
    for name in EXPIRED:
        path, plan = closed[name][:2]
        check(eligible.get(name) == (path, plan.LAUNCH) and (path.parent, plan.LAUNCH) not in bases,
              'Still in use or changed report')
        yield name, path, plan.LAUNCH


def validate(row, key, count, size):
    slots = {k: dict(files=0, missing=count+1, bytes=0) for k in ('0','1')}
    slots['inputs'] = dict(files=1, missing=0, bytes=size)
    check(size > 0 and row['committed'] is False and row['seed'] is True and row['launch'] == key
          and row['slots'] == slots and row['total_bytes'] == size, 'Expected only one shared input archive')


def run(receipt, tools, commit):
    token = _read(receipt.with_suffix('.stream'))
    folder, lease = Path(token['claimed']).parent, token['lease']
    owner = partial(reserve.active, receipt, token, folder)
    owner()
    devices = _read(folder/'deployed.json')['devices']
    sources = list(history(receipt, token, folder, devices))
    evidence = folder.parent.parent/('expired-e1396-'+folder.name)
    check(evidence.resolve() == evidence, 'Unexpected receipt directory')
    if commit:
        evidence.mkdir(exist_ok=True)
    apply = _bind(expired_inputs.apply_verified, RECEIPTS=evidence)
    api, secret = d.credentials(tools, ['vast-api-key', 'r2-checkpoints'])
    vast = d.v.Vast(api)
    d.lease.check(vast, receipt, lease)
    budget = QuotedBudget(receipt, vast, lease, owner)
    budget.reserve(4_194_304)
    with d.v.connect(vast, lease, receipt, reconnect=True, fingerprint=token['host']) as ssh:
        def guard():
            owner()
            check(ssh.get_transport().get_remote_server_key().fingerprint == token['host'], 'Changed host')

        guard()
        check(d.devices(ssh, lease['gpu']) == devices and len(set(devices)) == 2, 'Changed training pair')
        for name, path, key in sources:
            guard()
            _, allowed, digest = retire_inputs._inputs(path.parent, key)
            package = path.parent/'inputs.tar.gz'
            check(d.digest(package) == digest, 'Changed local archive')
            verify = partial(validate, key=key, count=len(allowed), size=package.stat().st_size)
            if commit:
                store = d.archives(name, secret)['scratch']
                call = partial(retire_sequence.closed_inputs, ssh, path, key, store, seed=True, guard=guard)
                apply(name, verify, call, guard)
            else:
                row = retire_inputs.retire(ssh, path.parent, key, seed=True)
                print(name, row['slots'], flush=True)
                verify(row)
        guard()
        print('Worker free bytes', d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--receipt', required=True, type=Path)
    cli.add_argument('--ssm-tools', required=True, type=Path)
    cli.add_argument('--commit', action='store_true')
    args = cli.parse_args()
    run(args.receipt.absolute(), args.ssm_tools, args.commit)
