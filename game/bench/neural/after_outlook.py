"""E1359. Continue the four original Summit learners only after a negative Outlook screen.

From operator game/ run after_outlook.py FOLDER --after OUTLOOK_ATTEMPT
--receipt LEASE --instance ID --ssm-tools TOOLS. Add --run to wait and
dispatch. A positive result exits successfully without creating an attempt.
Only an already selected, unclaimed waiter may use --resume-wait.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_outlook_space as storage
from checkpoint_window import regular, require
import outlook_results as previous
import traverse_follow as summit
from traverse_follow import follow, inputs, peer, plan, prior, space, traverse_results


ATTEMPT = 'attempt-967306230c274e848b9e20e4815e328e'
SELECTION = '5a270f0e54bb10df0d0285e025be2f5e57f54160bb68cb11586377a285a69cfb'


def origin():
    return previous.plan.TARGET.absolute()/ATTEMPT


def _screen(proof, reader):
    """Rebuild every archived update, panel and comparison before reading the decision."""
    raw = regular(proof).read_bytes()
    result = json.loads(raw)
    require(type(result) is dict and result.get('games') == 69_120
            and type(result.get('replication')) is dict and type(result['replication'].get('passes')) is bool
            and json.dumps(result, sort_keys=True, allow_nan=False)
            == json.dumps(reader(proof.parent), sort_keys=True, allow_nan=False)
            and regular(proof).read_bytes() == raw, 'Incomplete or changed Outlook evidence')
    return result['replication']['passes'], sha256(raw).hexdigest()


def decision(proof, reader):
    passed, digest = _screen(proof, reader)
    require(not passed, 'Replicate Outlook before continuing Traverse')
    return digest


def contract(folder, receipt, instance, after):
    require(folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and after == origin() and after.resolve(strict=True) == after
            and receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE
            and list(after.parent.glob('attempt-*')) == [after]
            and all(p == folder for p in folder.parent.glob('attempt-*')), 'Wrong Traverse or Outlook attempt')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == previous.protocol().launch
            and follow.d.digest(regular(after/'claimed.json')) == space.shared_failed.PINS['claimed.json'],
            'Changed Outlook assignment or claim')
    # Outlook owns the immediate lease handoff. Its parent, Summit, still
    # supplies all weights, optimizer state and rates to traverse_plan.build.
    parent = follow.predecessor(after, receipt, instance, summit.origin())
    require(parent['sha256'] == summit.SELECTION and parent['plan'] == plan.parents.LAUNCH
            and json.loads(regular(after/'selection.json').read_bytes())['after'] == parent,
            'Changed Summit predecessor')
    storage.check_bases(follow.check_bases(folder, receipt, instance, after, pinned))
    return after/'outlook.verified.json', previous.report


def gate(folder, receipt, key, instance, after):
    """Check again in stream_follow before any claim, including reattachment."""
    require(key and key == plan.LAUNCH == traverse_results.protocol().launch, 'Wrong Traverse plan')
    proof, reader = contract(folder, receipt, instance, after)
    inputs()
    decision(proof, reader)
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    deployment = json.loads(regular(after/'deployed.json').read_bytes())
    devices = deployment['devices']
    require(deployment == dict(key=previous.plan.LAUNCH, devices=devices, attempt=after.name)
            and isinstance(devices, list) and len(devices) == len(set(devices)) == 2,
            'Changed Outlook deployment')
    storage.previous_cleanup(after, devices)
    claim = folder/'claimed.json'
    if os.path.lexists(claim):
        require(follow.d.digest(regular(claim)) == space.shared_failed.PINS['claimed.json'],
                'Changed Traverse claim')
    else:
        require(peer.admit('traverse', receipt, lease), 'Traverse admission expired')


def watch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    require(plan.LAUNCH and traverse_results.protocol().launch == plan.LAUNCH, 'Missing Traverse reader')
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    proof, reader = contract(folder, receipt, instance, after)
    identity = dict(follow.selection(folder, receipt, plan.LAUNCH, instance),
                    after=follow.predecessor(folder, receipt, instance, after))
    original = peer.waiting_files(folder, identity) if resume_wait else None

    def guard():
        prior.safe(receipt, lease, instance)
        require(list(after.parent.glob('attempt-*')) == [after]
                and follow.d.digest(regular(after/'selection.json')) == SELECTION
                and not any(p != folder or not resume_wait for p in folder.parent.glob('attempt-*'))
                and (peer.waiting_files(folder, identity) == original if resume_wait else not os.path.lexists(folder)),
                'Changed Outlook or Traverse waiter')

    guard()
    inputs()
    print('Verified Summit continuation and Outlook assignment', flush=True)
    while not os.path.lexists(proof):
        if not run:
            return
        guard()
        time.sleep(20)
    guard()
    passed, digest = _screen(proof, reader)
    if passed:
        print('Replicate Outlook before continuing Traverse', flush=True)
        return
    if not run:
        return

    def validate():
        guard()
        require(follow.d.digest(regular(proof)) == digest, 'Changed Outlook publication')

    # No selection exists on a new attempt until the full screen is negative.
    # The shared controller checks the original waiter inode under its lock,
    # waits for this predecessor's clean idle ticket and re-enters gate().
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=True, resume_wait=resume_wait,
                        group='traverse', key=plan.LAUNCH, validate=validate, predecessor=contract):
        result = publish()
        print('Verified Traverse training', result['games'], flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('--after', type=Path, required=True)
    cli.add_argument('--receipt', type=Path, required=True)
    cli.add_argument('--instance', type=int, required=True)
    cli.add_argument('--ssm-tools', dest='tools', type=Path, required=True)
    cli.add_argument('--run', action='store_true')
    cli.add_argument('--resume-wait', action='store_true')
    watch(**vars(cli.parse_args()))
