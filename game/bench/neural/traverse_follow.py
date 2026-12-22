"""Continue the verified Summit optimizers on the same retained dual GPU lease.

Dry-run first. An attempt may be claimed only after the terminal report,
archive identities, deployment, predecessor chain and budget all agree.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import peer_follow as peer
import response_follow as prior
import stream_follow as follow
import stream_space as space
import summit_reclaim as storage
import summit_results as previous
import traverse_plan as plan
import traverse_results
from traverse_parents import ATTEMPT, SELECTION


def origin():
    return previous.plan.TARGET.absolute()/ATTEMPT


def inputs():
    require(plan.PLAN and plan.LAUNCH and plan.parents.PARENTS and plan.parents.REPORT,
            'Missing terminal or preview pins')
    require(follow.d.digest(regular(origin()/'selection.json')) == SELECTION
            and plan.build(origin(), check=True)['launch'] == plan.LAUNCH,
            'Changed Traverse inputs')


def contract(folder, receipt, instance, after):
    require(not list(Path('.neural/cloud-outlook-e1351').glob('attempt-*')), 'Summit assigned to Outlook')
    return successor(folder, receipt, instance, after, plan.TARGET)


def successor(folder, receipt, instance, after, target):
    require(target in (plan.TARGET, Path('.neural/cloud-outlook-e1351')), 'Unknown Summit successor')
    require(folder.parent == target.absolute() and folder.resolve() == folder
            and after == origin() and after.resolve(strict=True) == after
            and receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE,
            'Wrong Traverse handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == previous.protocol().launch == plan.parents.LAUNCH,
            'Changed Summit assignment')
    storage.check_bases(follow.check_bases(folder, receipt, instance, after, pinned))
    return after/'summit.verified.json', previous.report


def terminal(proof, reader):
    raw = regular(proof).read_bytes()
    require(plan.parents.REPORT and plan.parents.digest(raw) == plan.parents.REPORT,
            'Changed Summit report')
    require(json.dumps(json.loads(raw), sort_keys=True, allow_nan=False) ==
            json.dumps(reader(proof.parent), sort_keys=True, allow_nan=False),
            'Changed Summit terminal evidence')


def gate(folder, receipt, key, instance, after):
    require(key and key == plan.LAUNCH, 'Wrong Traverse plan')
    terminal(*contract(folder, receipt, instance, after))
    inputs()
    admit(folder, receipt, instance, after, 'traverse')


def admit(folder, receipt, instance, after, group):
    require(group in ('traverse', 'outlook'), 'Wrong Summit successor')
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    deployment = json.loads(regular(after/'deployed.json').read_bytes())
    devices = deployment['devices']
    require(deployment == dict(key=previous.plan.LAUNCH, devices=devices, attempt=after.name)
            and isinstance(devices, list) and len(devices) == len(set(devices)) == 2,
            'Changed Summit deployment')
    storage.previous_cleanup(after, devices)
    if not (folder/'claimed.json').exists():
        require(peer.admit(group, receipt, lease), 'Summit successor admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    require(plan.LAUNCH and traverse_results.protocol().launch == plan.LAUNCH, 'Missing Traverse reader')
    terminal(*contract(folder, receipt, instance, after))
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='traverse', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified Traverse training', result['games'], flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('--after', type=Path, required=True)
    cli.add_argument('--receipt', type=Path, required=True)
    cli.add_argument('--instance', type=int, required=True)
    cli.add_argument('--ssm-tools', dest='tools', type=Path, required=True)
    cli.add_argument('--run', action='store_true')
    cli.add_argument('--resume-wait', action='store_true')
    launch(**vars(cli.parse_args()))
