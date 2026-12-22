"""E1391. Make room for wave one during the first planning deployment.

From the operator use fork_reserve.py --receipt LEASE for local inventory,
add --ssm-tools SSM for remote preview, then --commit for verified retirement.
Protect all four Traverse endpoints, shared staging directories, active
workers, and every independent local and R2 archive.
"""
from argparse import ArgumentParser
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import closed_copies as copies
import closed_schedules as schedules
from expired_inputs import _read
import fork_panels
import fork_space as space_check
import retire_tapes
from span_window import _bind
from stream_follow import check, d
import stream_space as space
import summit_reclaim
import traverse_parents


OWNERS = {space.PLANNING[0]: fork_panels.SELECTION[0]}
SHORT = set(summit_reclaim.SHORT) | {space.OUTLOOK}
LONG = {space.TRAVERSE, space.SUMMIT, space.ASCENT}
REPORTS = space_check.REPORTS | summit_reclaim.SHORT | {
    space.GROW: schedules.REPORTS[space.GROW],
    space.REACH: schedules.REPORTS[space.REACH],
    space.ASCENT: 'b987e56a25ebade41185a202be833116315fc38a333a792297c5e162bd7f8e68',
    space.SUMMIT: traverse_parents.REPORT,
}
COPIES = _bind(copies.inventory, SHORT=SHORT, ARCHIVED=set(REPORTS), REPORTS=REPORTS)
DEALS = _bind(schedules.inventory, REPORTS=REPORTS, OWNERS=OWNERS)
CHAIN = _bind(schedules.assignments, OWNERS=OWNERS)
READER = _bind(copies.reader, SHORT=SHORT)
OWNER = _bind(schedules.active, OWNERS=OWNERS)


def active(receipt, token, folder):
    OWNER(receipt, token, folder)
    check(folder.parent.name == space.PLANNING[0] and token['lease']['id'] == space.shared_failed.INSTANCE
          and _read(folder/'deployed.json')['key'] == space_check.fork_plan.PINS[0][1]
          and d.digest(folder.parent.parent/('reclaim-e1389-'+folder.name)/'complete.json')
          == '7a0ef66d4c2a9c07340cef402be19a055864ade0affdea37cba50b9fea3da4b5',
          'Expected verified planning deployment and headroom')


def inventory(path, plan, rows, stamps):
    project = path.parent.name
    # Old long schedules through Reach were retired in E1276.
    jobs, (batch,) = COPIES(path, plan, rows, stamps, preserve_endpoints=project == space.TRAVERSE)
    targets, kept, sizes = batch
    if project in LONG:
        check_jobs, ((deals, ends, lengths),) = DEALS(plan, project, rows)
        check(check_jobs == jobs, 'Wrong schedule groups')
        for slot in ('0', '1'):
            expected = kept[slot] if project == space.TRAVERSE else targets[slot]
            check(ends[slot].items() <= expected.items() and not (deals[slot].keys() & targets[slot].keys()),
                  'Missing endpoint or repeated schedule')
            targets[slot].update(deals[slot])
            sizes[slot] += lengths[slot]
    for slot in ('0', '1'):
        check(not set(targets[slot]) & set(kept[slot]) and kept[slot]
              and all(k.startswith('.neural/'+jobs[int(slot)][0]+'/lane') for k in targets[slot]),
              'Changed protected files or training paths')
    return jobs, [batch]


def verified(folder, devices):
    studies = CHAIN(folder, devices, REPORTS, READER)
    stamps, result = {}, {}
    for project, (base, plan, rows, proof) in studies.items():
        names, batches = inventory(base, plan, rows, stamps)
        result[project] = (base, plan.LAUNCH, names, batches, proof)

    def recheck():
        check(set(result) == set(REPORTS) and len(stamps) == 2*len(REPORTS)
              and all(retire_tapes._stamp(p) == s for p, s in stamps.items()),
              'Changed independent terminal archive')

    recheck()
    return result, recheck


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--receipt', type=Path, required=True)
    cli.add_argument('--ssm-tools', type=Path)
    cli.add_argument('--commit', action='store_true')
    args = cli.parse_args()
    schedules.dispatch(args.receipt.absolute(), args.ssm_tools, args.commit, 'reserve-e1391', active, verified)
