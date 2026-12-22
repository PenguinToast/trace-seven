"""Wait for the final planning wave and continue only the ordinary optimizers.

Use advance_follow.py ATTEMPT --after PLANNING_ATTEMPT --receipt LEASE
--instance ID --ssm-tools TOOLS. Default is a local preflight. --run
uses the same project lease after a verified idle handoff. No new rental.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import advance_plan as plan
import advance_results
from checkpoint_window import regular, require
import fork_plan
import peer_follow as peer
import response_follow as prior
import stream_follow as follow
import stream_space as space


ATTEMPT = 'attempt-5f39c0b4a99bacb227f2bc521e058b37'
SELECTION = 'd7bb3f726e6bb3403a660876cbd99fe7abb9e56981a9ac3b93aff5b7ffbe5b9a'


def inputs():
    # The signed manifest carries the exact four ordinary endpoints. Only
    # the verified second planning wave may hand over the two devices.
    require(plan.LAUNCH and plan.LAUNCH == advance_results.protocol().launch
            and plan.predecessor.LAUNCH == plan.parents.LAUNCH
            and plan.predecessor.PLAN == plan.parents.PLAN, 'Missing Advance inputs')
    start = plan.predecessor.TARGET.absolute()/plan.parents.ATTEMPT
    require(plan.digest(regular(start/'selection.json').read_bytes()) == plan.parents.SELECTION
            and plan.digest(regular(start/'traverse.verified.json').read_bytes()) == plan.parents.REPORT,
            'Different ordinary source assignment or report')
    result = plan.build(check=True)
    require(result['launch'] == plan.LAUNCH and result['origins'] == plan.parents.PARENTS,
            'Different ordinary optimizer histories')


def contract(folder, receipt, instance, after):
    require(instance == space.shared_failed.INSTANCE and receipt.resolve(strict=True) == receipt
            and folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and all(f == folder for f in folder.parent.glob('attempt-*'))
            and after == fork_plan.TARGETS[1].absolute()/ATTEMPT
            and after.resolve(strict=True) == after, 'Wrong Advance handoff')
    reader = fork_plan.readers(1)
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == reader.protocol().launch,
            'Changed second wave selection')
    bases = follow.check_bases(folder, receipt, instance, after, pinned)
    require(bases[:3] == [(fork_plan.TARGETS[i].absolute(), fork_plan.PINS[i][1]) for i in (1, 0)]
            + [(plan.predecessor.TARGET.absolute(), plan.parents.LAUNCH)], 'Changed staging history')
    return after/'forksecond.verified.json', reader.report


def gate(folder, receipt, key, instance, after):
    require(key and key == plan.LAUNCH, 'Wrong Advance plan')
    proof, reader = contract(folder, receipt, instance, after)
    prior.verify_prior(proof, reader)
    inputs()
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    deployment = json.loads(regular(after/'deployed.json').read_bytes())
    devices = deployment['devices']
    require(deployment == dict(key=fork_plan.PINS[1][1], devices=devices, attempt=after.name)
            and isinstance(devices, list) and len(devices) == len(set(devices)) == 2
            and follow.d.digest(regular(after/'claimed.json')) == space.shared_failed.PINS['claimed.json'],
            'Different predecessor deployment or claim')
    if not (folder/'claimed.json').exists():
        require(peer.admit('advance', receipt, lease), 'Advance admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='advance', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified Advance training', result['games'], flush=True)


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
