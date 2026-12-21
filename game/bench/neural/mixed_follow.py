"""E1205. Equal-budget mixed sparring, gated on the existing Grow lease.

Use the same frozen parents, controls and training assignments as E1189.
Grow supplies only the verified queue boundary. No new instance is rented.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular, require
import grow_results as previous
import mixed_deploy as plan
import peer_follow as peer
import response_follow as prior
import stream_follow as follow
import stream_space as space


ATTEMPT = 'attempt-7b33529f9d214026b95823d0d297fb63'
SELECTION = '6e591f7c83acf300d49f79328ae99c4ac2b0fd4f16ef30141aa2c1c98e7a8441'


def recover(archive, name, count, terminal, *, destination=None):
    result = prior.recover_with(plan, 'mixed_restore.py', archive, name, count, terminal,
                                destination=destination)
    # The CPU restore reconstructs the original per-game assignment, then
    # checks the two Runner hashes and every audited update against it.
    training = result['training']
    jobs = {j['name']: j for j in plan.package.jobs()}
    require(training['replicate'] == jobs[name]['replicate']
            and training['runner'] != training['second_runner']
            and len(training['schedule_sha256']) == 64, 'Changed mixed assignment')
    return result


def validate_upload(job, item, path):
    job.check(item)
    require(job.folder.parent == plan.TARGET.absolute() and job.key == plan.LAUNCH
            and job.spec == plan.jobs()[job.index], 'Changed mixed upload identity')
    return recover(path, job.name, item.metadata['count'], item.terminal)


def report(folder):
    return prior.endpoints_from_journal(folder, plan, recover)


def inputs():
    controls = regular(Path('.neural/response-field-e1187/controls.json'))
    require(follow.d.digest(controls) == prior.CONTROLS and plan.build(check=True)['launch'] == plan.LAUNCH,
            'Changed controls or mixed deployment')
    subprocess.run([prior.cpu(), '-IB', HERE/'mixed_restore.py', '--help'],
                   check=True, stdout=subprocess.DEVNULL)


def contract(folder, receipt, instance, after):
    require(folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and after == previous.plan.TARGET.absolute()/ATTEMPT and after.resolve(strict=True) == after
            and receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE,
            'Wrong mixed handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == previous.protocol().launch,
            'Changed Grow assignment')
    follow.check_bases(folder, receipt, instance, after, pinned)
    return after/'grow.verified.json', previous.report


def gate(folder, receipt, key, instance, after):
    require(key == plan.LAUNCH, 'Wrong mixed plan')
    proof, reader = contract(folder, receipt, instance, after)
    inputs()
    prior.verify_prior(proof, reader)
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    if not (folder/'claimed.json').exists():
        require(peer.admit('mixed', receipt, lease), 'Mixed admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='mixed', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified mixed training', result['games'], flush=True)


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
