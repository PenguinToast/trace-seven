"""E1534. Queue one matched two-turn course behind verified Voyage."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import line_gate
import published_window
import voyage_results as previous
from checkpoint_window import regular, require
import peer_follow as peer
import response_follow as prior
import stream_follow as follow
import stream_space as space
import line_plan as plan
import line_results


# Same four jobs and transfer envelope as Voyage. This argument is
# only the resource class for peer.admit. Storage uses the Line launch.
ADMISSION = 'voyage'
ATTEMPT = 'attempt-11ff259804c043e4bc8a450381bc04c5'
SELECTION = '3e33541ff37fb9e15e22face6249b4c8197a94e895521910fd650cc53f75887f'
START = 'bed03ae7ed54145f3120959ddf0a8840cee977e0afcbee06af11add6f64eefb9'


def inputs():
    """Authenticate the four first batches before reserving and at handoff."""
    result = plan.build(check=True)
    require(previous.plan is plan.original and plan.LAUNCH == line_results.protocol().launch
            and result['launch'] == plan.LAUNCH and plan.LAUNCH != previous.protocol().launch
            and result['origins'] == plan.original.parents.PARENTS, 'Different line package')
    after = plan.original.TARGET.absolute()/ATTEMPT
    initial = regular(Path('.neural/voyage-field-e1505/through-0.json').absolute()).read_bytes()
    require(plan.digest(initial) == START, 'Different Voyage baseline')
    panels = json.loads(initial)['panels']
    jobs, course, scripts = previous._inputs(after)
    for job in jobs:
        name = job['name']
        files, manifest, _ = published_window.read(after, job)
        previous._review(files, manifest, job, course, scripts)
        for slot, lane in enumerate(plan.adapter.LANES):
            seed = plan.SEEDS[name][slot]
            marker = json.loads(files[lane+'/0000.ready.json'])
            first = marker['log'][-4]
            require(panels[name][lane+'-0']['sha'] == course.parents[name][lane]['checkpoint']
                    and line_gate.INITIAL[seed] == (first['decisions'], first['rollout_sha256'],
                                                   first['behavior_sha256']), 'Unmatched Voyage start')
        del files


def contract(folder, receipt, instance, after):
    require(instance == space.shared_failed.INSTANCE and receipt.resolve(strict=True) == receipt
            and folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and all(f == folder for f in folder.parent.glob('attempt-*'))
            and after == plan.original.TARGET.absolute()/ATTEMPT
            and after.resolve(strict=True) == after, 'Wrong Line handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == plan.original.LAUNCH
            and pinned['plan'] == previous.protocol().launch, 'Changed Voyage selection')
    bases = follow.check_bases(folder, receipt, instance, after, pinned)
    require(bases[:1] == [(after.parent, plan.original.LAUNCH)], 'Changed deployment source')
    return after/'voyage.verified.json', previous.report


def gate(folder, receipt, key, instance, after):
    require(key and key == plan.LAUNCH, 'Wrong Line plan')
    proof, reader = contract(folder, receipt, instance, after)
    prior.verify_prior(proof, reader)
    inputs()
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    deployment = json.loads(regular(after/'deployed.json').read_bytes())
    devices = deployment['devices']
    require(deployment == dict(key=plan.original.LAUNCH, devices=devices, attempt=after.name)
            and isinstance(devices, list) and len(devices) == len(set(devices)) == 2
            and follow.d.digest(regular(after/'claimed.json')) == space.shared_failed.PINS['claimed.json'],
            'Different predecessor deployment or claim')
    if not (folder/'claimed.json').exists():
        require(peer.admit(ADMISSION, receipt, lease), 'Line admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group=ADMISSION, key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified Line training', result['games'], flush=True)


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
