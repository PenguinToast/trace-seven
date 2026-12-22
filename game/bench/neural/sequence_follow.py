"""E1276. Only after a negative Stitch screen and a verified Ascent handoff."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import stitch_follow
import stitch_results
import peer_follow as peer
import ascent_results
import response_follow as prior
import sequence_plan as plan
import sequence_results
import stream_follow as follow
import stream_space as space


ATTEMPT = 'attempt-ae94b264b53d441b880c767c16e02c5e'
SELECTION = '33ab158f16065ad7a2f2a3a4615dc41368e97238ef67cf9680fbf4ead366f92b'


PILOT = 'attempt-3c87d84451e047159b8c064d9bfc305f'
PILOT_SELECTION = '98db48fecab16552705c546dfbaba498ea1d941a5158d3e9708df017b169dd2d'


def decision():
    # Recompute the preregistered screen from both verified Stitch endpoints.
    # A successful pilot reserves the next slot for replication.
    folder = stitch_results.plan.TARGET.absolute()/PILOT
    require(folder.resolve(strict=True) == folder
            and follow.d.digest(regular(folder/'selection.json')) == PILOT_SELECTION,
            'Wrong Stitch comparison')
    result = stitch_results.report(folder)
    require(json.loads(regular(folder/'stitch.verified.json').read_bytes())
            == json.loads(json.dumps(result, allow_nan=False)), 'Changed Stitch evidence')
    require(result['replication']['passes'] is False, 'Replicate Stitch before testing Sequence')


def inputs():
    decision()
    origin = stitch_follow.reach_results.plan.TARGET.absolute()/stitch_follow.ATTEMPT
    require(follow.d.digest(regular(origin/'selection.json')) == stitch_follow.SELECTION
            and plan.build(origin, check=True)['launch'] == plan.LAUNCH,
            'Changed Sequence comparison or Reach lineage')


def contract(folder, receipt, instance, after):
    require(folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and after == ascent_results.plan.TARGET.absolute()/ATTEMPT and after.resolve(strict=True) == after
            and receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE,
            'Wrong Sequence handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == ascent_results.protocol().launch,
            'Changed Ascent assignment')
    follow.check_bases(folder, receipt, instance, after, pinned)
    return after/'ascent.verified.json', ascent_results.report


def gate(folder, receipt, key, instance, after):
    require(key == plan.LAUNCH, 'Wrong Sequence plan')
    proof, reader = contract(folder, receipt, instance, after)
    inputs()
    prior.verify_prior(proof, reader)
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    if not (folder/'claimed.json').exists():
        require(peer.admit('sequence', receipt, lease), 'Sequence admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    require(sequence_results.protocol().launch == plan.LAUNCH, 'Missing Sequence reader')
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='sequence', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified Sequence training', result['games'], flush=True)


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
