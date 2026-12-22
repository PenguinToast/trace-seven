"""E1278. Only after a verified negative Sequence screen."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import stitch_follow
import peer_follow as peer
import sequence_results as previous
import response_follow as prior
import unroll_plan as plan
import unroll_results
import stream_follow as follow
import stream_space as space


ATTEMPT = 'attempt-669c543047674898a2cf26d48834e792'
SELECTION = 'f66155a24ffaa1f70210a9acd07df0a6478e10e2b53f6fcc5c71e16258359821'


def decision(proof, reader):
    result = json.loads(regular(proof).read_bytes())
    require(result == json.loads(json.dumps(reader(proof.parent), allow_nan=False)), 'Changed predecessor evidence')
    require(result['replication']['passes'] is False,
            'Replicate Sequence before testing Unroll')


def inputs():
    origin = stitch_follow.reach_results.plan.TARGET.absolute()/stitch_follow.ATTEMPT
    require(follow.d.digest(regular(origin/'selection.json')) == stitch_follow.SELECTION
            and plan.build(origin, check=True)['launch'] == plan.LAUNCH,
            'Changed Unroll comparison or Reach lineage')


def contract(folder, receipt, instance, after):
    require(folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and after == previous.plan.TARGET.absolute()/ATTEMPT and after.resolve(strict=True) == after
            and receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE,
            'Wrong Unroll handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == previous.protocol().launch,
            'Changed Sequence assignment')
    follow.check_bases(folder, receipt, instance, after, pinned)
    return after/'sequence.verified.json', previous.report


def gate(folder, receipt, key, instance, after):
    require(key == plan.LAUNCH, 'Wrong Unroll plan')
    proof, reader = contract(folder, receipt, instance, after)
    inputs()
    decision(proof, reader)
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    if not (folder/'claimed.json').exists():
        require(peer.admit('unroll', receipt, lease), 'Unroll admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    require(unroll_results.protocol().launch == plan.LAUNCH, 'Missing Unroll reader')
    if run:
        decision(*contract(folder, receipt, instance, after))
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='unroll', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified Unroll training', result['games'], flush=True)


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
