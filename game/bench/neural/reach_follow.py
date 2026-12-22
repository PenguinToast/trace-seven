"""E1239. A fixed four-Scratch baseline following the mixed sparring study.

The mixed sparring outputs are only handoff evidence. Neither opponents
nor optimizer states are derived from their performance.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import reach_plan as plan
import reach_results
import peer_follow as peer
import mixed_follow as mixed
import response_follow as prior
import stream_follow as follow
import stream_space as space
import grow_plan


ATTEMPT = 'attempt-742ac5b90235461b9f7bdc6799e954c3'
SELECTION = '9fa025dd3a8d78e0a04fc997bbdfa495946ec872cb33a42c3e2bfce5e532a8ad'


def inputs():
    origin = grow_plan.TARGET.absolute()/mixed.ATTEMPT
    require(follow.d.digest(regular(origin/'selection.json')) == mixed.SELECTION
            and (plan.parents.PLAN, plan.parents.LAUNCH) == (grow_plan.PLAN, grow_plan.LAUNCH)
            and plan.build(origin, check=True)['launch'] == plan.LAUNCH,
            'Changed four-policy baseline or parent proof')


def contract(folder, receipt, instance, after):
    require(folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and after == mixed.plan.TARGET.absolute()/ATTEMPT and after.resolve(strict=True) == after
            and receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE,
            'Wrong Reach handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == mixed.plan.LAUNCH,
            'Changed mixed sparring assignment')
    follow.check_bases(folder, receipt, instance, after, pinned)
    return after/'mixed.verified.json', mixed.report


def gate(folder, receipt, key, instance, after):
    require(key == plan.LAUNCH, 'Wrong Reach plan')
    proof, reader = contract(folder, receipt, instance, after)
    inputs()
    prior.verify_prior(proof, reader)
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    if not (folder/'claimed.json').exists():
        require(peer.admit('reach', receipt, lease), 'Reach admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    # Bind the same verifier before waiting, including after a local restart.
    require(reach_results.protocol().launch == plan.LAUNCH, 'Missing baseline reader')
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='reach', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified Reach training', result['games'], flush=True)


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
