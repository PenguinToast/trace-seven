"""E1268. Retain the two-device lease through Stitch, continuing only Reach.

Wait for the exclusive predecessor and its verified terminal archives.
All four learner states are pinned independently of the comparison.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import ascent_plan as plan
import ascent_results
import peer_follow as peer
import response_follow as prior
import stitch_follow as stitch
import stitch_results
import stream_follow as follow
import stream_space as space


ATTEMPT = 'attempt-3c87d84451e047159b8c064d9bfc305f'
SELECTION = '98db48fecab16552705c546dfbaba498ea1d941a5158d3e9708df017b169dd2d'


def inputs():
    parent = plan.predecessor
    origin = parent.TARGET.absolute()/stitch.ATTEMPT
    require(follow.d.digest(regular(origin/'selection.json')) == stitch.SELECTION
            and (plan.parents.PLAN, plan.parents.LAUNCH) == (parent.PLAN, parent.LAUNCH)
            and plan.build(origin, check=True)['launch'] == plan.LAUNCH,
            'Changed Ascent baseline or Reach parents')


def contract(folder, receipt, instance, after):
    require(folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and after == stitch.plan.TARGET.absolute()/ATTEMPT and after.resolve(strict=True) == after
            and receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE,
            'Wrong Ascent handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == stitch.plan.LAUNCH,
            'Changed Stitch assignment')
    follow.check_bases(folder, receipt, instance, after, pinned)
    return after/'stitch.verified.json', stitch_results.report


def gate(folder, receipt, key, instance, after):
    require(plan.LAUNCH and key == plan.LAUNCH, 'Wrong Ascent plan')
    proof, reader = contract(folder, receipt, instance, after)
    inputs()
    prior.verify_prior(proof, reader)
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    if not (folder/'claimed.json').exists():
        require(peer.admit('ascent', receipt, lease), 'Ascent admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    require(ascent_results.protocol().launch == plan.LAUNCH, 'Missing Ascent reader')
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='ascent', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified Ascent training', result['games'], flush=True)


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
