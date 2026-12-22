"""E1505. Hand the retained pair from verified Advance to Voyage."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import advance_results as previous
from checkpoint_window import regular, require
import peer_follow as peer
import response_follow as prior
import stream_follow as follow
import stream_space as space
import voyage_plan as plan
import voyage_results


def inputs():
    binding = plan.parents
    require(plan.LAUNCH and plan.LAUNCH == voyage_results.protocol().launch
            and plan.predecessor is previous.plan and plan.predecessor.PLAN == binding.PLAN
            and plan.predecessor.LAUNCH == binding.LAUNCH and binding.REPORT and binding.PARENTS,
            'Expected signed Advance and Voyage courses')
    start = plan.predecessor.TARGET.absolute()/binding.ATTEMPT
    require(plan.digest(regular(start/'selection.json').read_bytes()) == binding.SELECTION
            and plan.digest(regular(start/'advance.verified.json').read_bytes()) == binding.REPORT,
            'Different source assignment or terminal report')
    result = plan.build(check=True)
    require(result['launch'] == plan.LAUNCH and result['origins'] == binding.PARENTS,
            'Different optimizer histories')


def contract(folder, receipt, instance, after):
    require(instance == space.shared_failed.INSTANCE and receipt.resolve(strict=True) == receipt
            and folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and all(f == folder for f in folder.parent.glob('attempt-*'))
            and after == plan.predecessor.TARGET.absolute()/plan.parents.ATTEMPT
            and after.resolve(strict=True) == after, 'Wrong Voyage handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == plan.parents.SELECTION and pinned['plan'] == plan.parents.LAUNCH
            and pinned['plan'] == previous.protocol().launch, 'Changed Advance selection')
    bases = follow.check_bases(folder, receipt, instance, after, pinned)
    require(bases[:1] == [(after.parent, plan.parents.LAUNCH)], 'Changed deployment source')
    return after/'advance.verified.json', previous.report


def gate(folder, receipt, key, instance, after):
    require(key and key == plan.LAUNCH, 'Wrong Voyage plan')
    proof, reader = contract(folder, receipt, instance, after)
    prior.verify_prior(proof, reader)
    inputs()
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    deployment = json.loads(regular(after/'deployed.json').read_bytes())
    devices = deployment['devices']
    require(deployment == dict(key=plan.parents.LAUNCH, devices=devices, attempt=after.name)
            and isinstance(devices, list) and len(devices) == len(set(devices)) == 2
            and follow.d.digest(regular(after/'claimed.json')) == space.shared_failed.PINS['claimed.json'],
            'Different predecessor deployment or claim')
    if not (folder/'claimed.json').exists():
        require(peer.admit('voyage', receipt, lease), 'Voyage admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='voyage', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified Voyage training', result['games'], flush=True)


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
