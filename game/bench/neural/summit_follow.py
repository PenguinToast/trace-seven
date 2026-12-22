"""E1293. Only after a verified negative Unroll screen."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import sequence_follow
import peer_follow as peer
import unroll_results as previous
import response_follow as prior
import summit_plan as plan
import summit_results
import stream_follow as follow
import stream_space as space
import summit_space as storage


ATTEMPT = 'attempt-57d1e4513abf4a2e96f7422df0a78c44'
SELECTION = '2800551cf900eeeac0004a800786348baf51ee56f80c5ab6cf86c421ed9d7ad8'


def decision(proof, reader):
    result = json.loads(regular(proof).read_bytes())
    require(json.dumps(result, sort_keys=True, allow_nan=False) ==
            json.dumps(reader(proof.parent), sort_keys=True, allow_nan=False), 'Changed predecessor evidence')
    require(result['replication']['passes'] is False,
            'Replicate Unroll before continuing Summit')


def inputs():
    origin = sequence_follow.ascent_results.plan.TARGET.absolute()/sequence_follow.ATTEMPT
    require(follow.d.digest(regular(origin/'selection.json')) == sequence_follow.SELECTION
            and plan.build(origin, check=True)['launch'] == plan.LAUNCH,
            'Changed Summit continuation or Ascent lineage')


def contract(folder, receipt, instance, after):
    return handoff(folder, receipt, instance, after, ATTEMPT, SELECTION, storage)


def handoff(folder, receipt, instance, after, attempt, selection, cleanup):
    require(folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and after == previous.plan.TARGET.absolute()/attempt and after.resolve(strict=True) == after
            and receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE,
            'Wrong Summit handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == selection and pinned['plan'] == previous.protocol().launch,
            'Changed Unroll assignment')
    cleanup.check_bases(follow.check_bases(folder, receipt, instance, after, pinned))
    return after/'unroll.verified.json', previous.report


def gate(folder, receipt, key, instance, after):
    admit(folder, receipt, key, instance, after, contract, storage)


def admit(folder, receipt, key, instance, after, predecessor, cleanup):
    require(key == plan.LAUNCH, 'Wrong Summit plan')
    proof, reader = predecessor(folder, receipt, instance, after)
    inputs()
    decision(proof, reader)
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    # Earlier retirement receipts also cover inputs outside the four staging bases.
    deployment = json.loads(regular(after/'deployed.json').read_bytes())
    devices = deployment['devices']
    require(deployment == dict(key=previous.plan.LAUNCH, devices=devices, attempt=after.name)
            and isinstance(devices, list) and len(devices) == len(set(devices)) == 2,
            'Changed Unroll deployment')
    cleanup.previous_cleanup(after, devices)
    if not (folder/'claimed.json').exists():
        require(peer.admit('summit', receipt, lease), 'Summit admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    start(folder, receipt, instance, tools, after, contract, run=run, resume_wait=resume_wait)


def start(folder, receipt, instance, tools, after, predecessor, *, run, resume_wait):
    require(summit_results.protocol().launch == plan.LAUNCH, 'Missing Summit reader')
    if run:
        decision(*predecessor(folder, receipt, instance, after))
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='summit', key=plan.LAUNCH, validate=inputs, predecessor=predecessor):
        result = publish()
        print('Verified Summit training', result['games'], flush=True)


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
