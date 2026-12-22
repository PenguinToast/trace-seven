"""E1306. Run the reserved E1278 plan after the completed Cadence replication.

Cadence is a scheduling dependency. Its result and weights never enter
either learner. E1288's earlier experiment and decision stay unchanged.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_cadence_space as storage
import cadence_follow as source
import cadence_results as previous
from checkpoint_window import regular, require
import peer_follow as peer
import response_follow as prior
import stream_follow as follow
import stream_space as space
import unroll_plan as plan
import unroll_results


ATTEMPT = 'attempt-8a0b153cd2e145baa3b7c3140cece899'
SELECTION = '140ff517db2e136778df87e61a807b06af43b6daad8d52e3024c4116213e1696'


def decision(proof, reader):
    report = json.loads(regular(proof).read_bytes())
    require(report.get('games') == 69_120 and type(report.get('replication', {}).get('passes')) is bool
            and json.dumps(report, sort_keys=True, allow_nan=False) ==
            json.dumps(reader(proof.parent), sort_keys=True, allow_nan=False),
            'Incomplete or changed Cadence result')
    return report['replication']['passes']


def inputs():
    # Both packages use the identical two Reach optimizers. Recheck
    # their physical archives even when no remote delta cache is usable.
    import stitch_follow
    reach = stitch_follow.reach_results
    origin = reach.plan.TARGET.absolute()/stitch_follow.ATTEMPT
    require(follow.d.digest(regular(origin/'selection.json')) == stitch_follow.SELECTION
            and plan.build(check=True)['launch'] == plan.LAUNCH, 'Changed Unroll inputs')
    sealed, course, _ = plan._sealed(plan.TARGET)
    expected = reach.protocol()
    old = reach.plan._sealed(origin.parent)[0]
    require(old['launch'] == expected.launch and old['plan'] == expected.manifest
            and sealed['origins'] == plan.parents.PARENTS, 'Different Reach launch')
    source.recheck_origins(origin, expected, course.parents)


def contract(folder, receipt, instance, after):
    require(folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and after == previous.plan.TARGET.absolute()/ATTEMPT and after.resolve(strict=True) == after
            and receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE,
            'Wrong Unroll successor or Cadence predecessor')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == previous.protocol().launch,
            'Changed Cadence selection')
    storage.check_bases(follow.check_bases(folder, receipt, instance, after, pinned))
    deployment = json.loads(regular(after/'deployed.json').read_bytes())
    devices = deployment['devices']
    require(deployment == dict(key=previous.plan.LAUNCH, devices=devices, attempt=after.name)
            and isinstance(devices, list) and len(devices) == len(set(devices)) == 2,
            'Changed Cadence deployment')
    storage.previous_cleanup(after, devices)
    return after/'cadence.verified.json', previous.report


def gate(folder, receipt, key, instance, after):
    require(key == plan.LAUNCH, 'Unexpected Unroll deployment')
    proof, reader = contract(folder, receipt, instance, after)
    inputs()
    decision(proof, reader)
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    if not (folder/'claimed.json').exists():
        require(peer.admit('unroll', receipt, lease), 'Unroll admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    require(unroll_results.protocol().launch == plan.LAUNCH, 'Missing Unroll reader')
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='unroll', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        report = publish()
        print('Verified Unroll training', report['games'], flush=True)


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
