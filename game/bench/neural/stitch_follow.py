"""E1259. Compare two Scratch forks per GPU after Reach is fully verified.

Reach supplies the handoff. The two lower-rate optimizers come from Grow.
The operator can only reuse the supervised pair, with no lease renewal.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import grow_plan
import mixed_follow
import peer_follow as peer
import reach_results
import response_follow as prior
import stitch_plan as plan
import stitch_results
import stream_follow as follow
import stream_space as space


ATTEMPT = 'attempt-075bff81df194a22a844dd8d3f011253'
SELECTION = '453dfa7fbb1a4d44219a352def80c6f66b89170f22917f191ca176c95d2f759e'


def inputs():
    origin = grow_plan.TARGET.absolute()/mixed_follow.ATTEMPT
    require(follow.d.digest(regular(origin/'selection.json')) == mixed_follow.SELECTION
            and plan.build(origin, check=True)['launch'] == plan.LAUNCH,
            'Changed Stitch comparison or Grow lineage')


def contract(folder, receipt, instance, after):
    require(folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and after == reach_results.plan.TARGET.absolute()/ATTEMPT and after.resolve(strict=True) == after
            and receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE,
            'Wrong Stitch handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == reach_results.protocol().launch,
            'Changed Reach assignment')
    follow.check_bases(folder, receipt, instance, after, pinned)
    return after/'reach.verified.json', reach_results.report


def gate(folder, receipt, key, instance, after):
    require(key == plan.LAUNCH, 'Wrong Stitch plan')
    proof, reader = contract(folder, receipt, instance, after)
    inputs()
    prior.verify_prior(proof, reader)
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    if not (folder/'claimed.json').exists():
        require(peer.admit('stitch', receipt, lease), 'Stitch admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    require(stitch_results.protocol().launch == plan.LAUNCH, 'Missing Stitch reader')
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='stitch', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified Stitch training', result['games'], flush=True)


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
