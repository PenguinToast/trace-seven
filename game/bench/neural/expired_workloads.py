"""Retire five closed pairs of archived deal schedules during deployed E815 only.

From game/ run python -IB bench/neural/expired_workloads.py --receipt LEASE
for offline verification. Add --run --ssm-tools DIR on the trusted operator.
Keep all staging seeds and signed archives, every weight and marker, and
the E815 handoff and live outputs. Only the sidecar writes new receipts.
"""
import argparse
from functools import partial
import os
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_cost_space as handoff
import archived_workloads as archived
import expired_inputs as inputs
import retire_tapes as tapes
from stream_follow import check, d


ADMISSION = 'd817c0db6f2742d091ad5504862a5bab6f7763d106f465cc62162e8c0c7cf680'
REMAINING = ('cloud-warm-e475', 'cloud-mix-e465', 'cloud-tail-e455',
             'cloud-window-e449', 'cloud-cost-e803')


def _inventory(group, row):
    check(row['launch'] == group.launch and row['proof'][group.report.name] == group.sha
          and row['files'] == 4 and row['total_bytes'] == group.size
          and row['committed'] is False and len(row['batches']) == 1, 'Changed schedule receipt')
    batch, = row['batches']
    slots = {k: dict(files=2, bytes=group.size//2, missing=0) for k in ('0', '1')}
    check(batch['launch'] == group.launch and batch['slots'] == slots and batch['seed'] is False
          and batch['committed'] is False and batch['total_bytes'] == group.size
          and re.fullmatch('[0-9a-f]{64}', batch['token']), 'Changed schedule inventory')


def pending(groups, folder):
    """The E815 admission owns exactly the first ten pairs of removal receipts."""
    anchor, *older = groups
    check(len(older) == 14 and len({g.launch for g in groups}) == len(groups)
          and tuple(g.project for g in (*older[10:], anchor)) == REMAINING,
          'Changed deployment order or launch')
    for i, group in enumerate(older + [anchor]):
        pair = [folder/f'{group.project}.workloads.{phase}.json' for phase in ('preview', 'done')]
        if i < 10:
            preview, done = map(inputs._read, pair)
            _inventory(group, preview)
            check(done == dict(preview, committed=True), 'Changed handoff retirement')
        else:
            check(not any(map(os.path.lexists, pair)), 'Unexpected handoff retirement')
    return (*older[10:], anchor)


def scope(chain, receipt, devices):
    folder, key = chain[-1]
    after, prior = chain[-2]
    complete = folder/handoff.COMPLETE
    check(folder == inputs.ACTIVE.absolute() and key == inputs.interaction_plan.LAUNCH
          and prior == handoff.cost.LAUNCH and d.digest(complete) == ADMISSION
          and inputs._read(complete) == handoff._proof(folder, key, after, devices)
          and inputs._read(folder/'deployed.json') == dict(key=key, devices=devices, attempt=folder.name),
          'Expected original completed E815 admission and deployment')
    groups = archived.inventory(after, receipt, devices, include_anchor=True)
    return pending(groups, folder)


def _schedules(ssh, group, store, guard, preview=None):
    with archived.evidence(group, store, guard, include_anchor=True) as (names, batches, proof, verify):
        return tapes._retire(ssh, group.launch, names, batches, proof, verify, preview)


def release(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    check(folder == inputs.ACTIVE.absolute(), 'Expected live E815 only')
    with inputs.sidecar(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget,
                        reserve=8_388_608) as (chain, _, verify, secret):
        groups = scope(chain, receipt, devices)
        for group in groups:
            budget.reserve(0)
            store = d.archives(group.project, secret)['scratch']
            call = partial(_schedules, ssh, group, store, verify)
            inputs.apply_verified(group.project+'.workloads', partial(_inventory, group), call, verify)
        verify()
        return int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))


def offline(groups):
    """Require two original archives, matching schedules and all retained markers per group."""
    for group in groups:
        spec = tapes._protocol(group.project, group.launch)
        jobs, _ = archived.heads.plan(group.folder.parent, study=spec)
        report = inputs._read(group.report)
        digests = archived.heads.receipts(group.folder/'campaign.log', group.folder, study=spec)
        check(len(jobs) == 2 and list(spec.seeds) == [j['name'] for j in jobs], 'Wrong job pair')
        for job, device in zip(jobs, report['devices'], strict=True):
            name = job['name']
            path = group.folder/(name+'.tar.gz')
            archived._schedules(path, job, device, digests[name], group.size)
        print('Verified local schedules', group.project, group.size, flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--receipt', type=Path, required=True)
    parser.add_argument('--run', action='store_true')
    parser.add_argument('--ssm-tools', type=Path)
    args = parser.parse_args()
    chain = inputs.history()
    lease = args.receipt.absolute()
    if args.run:
        check(args.ssm_tools, 'Need operator tools for live retirement')
        print('Worker free bytes', inputs.run(chain, lease, args.ssm_tools.resolve(strict=True), operation=release))
    else:
        offline(scope(chain, lease, inputs._read(inputs.ACTIVE.absolute()/'deployed.json')['devices']))
