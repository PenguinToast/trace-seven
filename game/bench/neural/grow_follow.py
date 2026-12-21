"""E1201. A fixed four-Scratch baseline following the specialist study.

The specialist outputs are only handoff evidence. Neither opponents
nor optimizer states are derived from their performance.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import grow_plan as plan
import grow_results
import peer_follow as peer
import response_follow as prior
import stream_follow as follow
import stream_space as space
import sustain_plan


ATTEMPT = 'attempt-7e97f149f56843808ae49ea3f1617809'
SELECTION = '51693796cde1a49dff23ea32ee95437725d08191cb94ec2890321ecfe9ee7c40'


def inputs():
    origin = sustain_plan.TARGET.absolute()/space.SUSTAIN_ATTEMPT
    require(follow.d.digest(regular(origin/'selection.json')) == space.SUSTAIN_SELECTION
            and (plan.parents.PLAN, plan.parents.LAUNCH) == (sustain_plan.PLAN, sustain_plan.LAUNCH)
            and plan.build(origin, check=True)['launch'] == plan.LAUNCH,
            'Changed four-policy baseline or parent proof')


def contract(folder, receipt, instance, after):
    require(folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and after == prior.plan.TARGET.absolute()/ATTEMPT and after.resolve(strict=True) == after
            and receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE,
            'Wrong Grow handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == prior.plan.LAUNCH,
            'Changed specialist assignment')
    follow.check_bases(folder, receipt, instance, after, pinned)
    return after/'response.verified.json', prior.report


def gate(folder, receipt, key, instance, after):
    require(key == plan.LAUNCH, 'Wrong Grow plan')
    proof, reader = contract(folder, receipt, instance, after)
    inputs()
    prior.verify_prior(proof, reader)
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    if not (folder/'claimed.json').exists():
        require(peer.admit('grow', receipt, lease), 'Grow admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    # Bind the same verifier before waiting, including after a local restart.
    require(grow_results.protocol().launch == plan.LAUNCH, 'Missing baseline reader')
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='grow', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified Grow training', result['games'], flush=True)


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
