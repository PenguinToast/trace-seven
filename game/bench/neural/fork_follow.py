"""Admit each Scratch planning wave on the existing project lease only.

The previous course hands over the lease, never the weights. Both packages
start at exactly the four sealed pre-Traverse optimizer states.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import fork_assignment
import fork_plan
import peer_follow as peer
import response_follow as prior
import stream_follow as follow
import stream_space as space
import traverse_results


def wave_for(folder):
    wave = fork_plan.ROOTS.index(folder.parent.name)
    require(folder.parent == fork_plan.TARGETS[wave].absolute() and folder.resolve() == folder
            and all(p == folder for p in folder.parent.glob('attempt-*')), 'Wrong planning attempt')
    return wave


def predecessor(wave):
    if wave == 0:
        return traverse_results, 'traverse'
    return fork_plan.readers(0), fork_plan.GROUPS[0]


def contract(folder, receipt, instance, after):
    wave = wave_for(folder)
    before, group = predecessor(wave)
    baseline = traverse_results.plan.TARGET.absolute()/fork_assignment.ATTEMPT
    require(receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE
            and after.parent == before.plan.TARGET.absolute() and after.resolve(strict=True) == after
            and list(after.parent.glob('attempt-*')) == [after]
            and follow.d.digest(regular(baseline/'selection.json')) == fork_assignment.SELECTION,
            'Unexpected planning handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['plan'] == before.protocol().launch, 'Unexpected planning predecessor')
    if wave == 0:
        require(after == baseline and pinned['sha256'] == fork_assignment.SELECTION, 'Wrong baseline')
    else:
        link = follow.predecessor(after, receipt, instance, baseline)
        require(link['sha256'] == fork_assignment.SELECTION and link['plan'] == fork_assignment.LAUNCH
                and json.loads(regular(after/'selection.json').read_bytes())['after'] == link,
                'Unmatched first planning wave')
    return after/(group+'.verified.json'), before.report


def inputs(wave):
    app = fork_plan.course(wave)
    require(app.LAUNCH == fork_plan.readers(wave).protocol().launch
            and fork_plan.original._sealed(fork_plan.original.TARGET)[0]['launch'] == fork_assignment.LAUNCH
            and fork_plan.build(wave, check=True)['launch'] == app.LAUNCH, 'Changed planning inputs')


def gate(folder, receipt, key, instance, after):
    wave = wave_for(folder)
    require(key and key == fork_plan.course(wave).LAUNCH, 'Wrong planning wave key')
    prior.verify_prior(*contract(folder, receipt, instance, after))
    inputs(wave)
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    deployment = json.loads(regular(after/'deployed.json').read_bytes())
    devices = deployment['devices']
    require(deployment == dict(key=predecessor(wave)[0].protocol().launch, devices=devices, attempt=after.name)
            and isinstance(devices, list) and len(devices) == len(set(devices)) == 2
            and follow.d.digest(regular(after/'claimed.json')) == space.shared_failed.PINS['claimed.json'],
            'Changed predecessor deployment or claim')
    if not (folder/'claimed.json').exists():
        require(peer.admit(fork_plan.GROUPS[wave], receipt, lease), 'Planning admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    wave = wave_for(folder)
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group=fork_plan.GROUPS[wave], key=fork_plan.course(wave).LAUNCH,
                        validate=lambda: inputs(wave), predecessor=contract):
        result = publish()
        print('Verified planning wave', wave, result['games'], flush=True)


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
