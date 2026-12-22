"""Wait for the two planning screens without reserving a GPU or a queue entry.

A positive result leaves the pair open for replication. This process cannot
start either experiment, repair a failed predecessor, or acquire a lease.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import summit_follow as summit
import unroll_follow as unroll


def pending(after, receipt, instance):
    """Check the future assignment even before Unroll has a directory."""
    require(after == unroll.plan.TARGET.absolute()/summit.ATTEMPT and after.resolve() == after,
            'Wrong pending Unroll attempt')
    seq = unroll.previous.plan.TARGET.absolute()/unroll.ATTEMPT
    proof = unroll.contract(after, receipt, instance, seq)
    select = unroll.follow.selection(after, receipt, unroll.plan.LAUNCH, instance)
    select['after'] = unroll.follow.predecessor(after, receipt, instance, seq)
    unroll_bases = unroll.follow.check_bases(after, receipt, instance, seq, select['after'])
    summit.storage.prior.check_bases(unroll_bases)
    # Match cloud_lease._save_marker identically without publishing anything.
    raw = json.dumps(select, allow_nan=False).encode()
    require(sha256(raw).hexdigest() == summit.SELECTION, 'Changed planned Unroll selection')
    return proof


def negative(name, proof, reader, guard):
    print('Waiting for verified', name, 'result', flush=True)
    while True:
        guard()
        if os.path.lexists(proof):
            break
        time.sleep(20)
    value = json.loads(regular(proof).read_bytes())
    passed = value['replication']['passes']
    require(type(passed) is bool, 'Non-boolean replication decision')
    # Make the decision from exactly the bytes checked against the recomputation.
    reproduced = json.loads(json.dumps(reader(proof.parent), allow_nan=False))
    require(value == reproduced and reproduced['replication']['passes'] is passed,
            'Changed planning evidence')
    if passed:
        print('Replicate', name, 'before Summit', flush=True)
    return not passed


def watch(folder, receipt, instance, tools, after, *, run=False):
    lease = json.loads(regular(receipt).read_bytes())
    require(folder.parent == summit.plan.TARGET.absolute() and folder.resolve() == folder
            and instance == summit.space.shared_failed.INSTANCE, 'Wrong Summit assignment')

    def guard():
        summit.prior.safe(receipt, lease, instance)
        require(not any(folder.parent.glob('attempt-*')), 'Another Summit attempt appeared')
        require(all(p == after for p in after.parent.glob('attempt-*')), 'Another Unroll attempt appeared')

    guard()
    proof = pending(after, receipt, instance)
    summit.inputs()
    summit.follow.selection(folder, receipt, summit.plan.LAUNCH, instance)
    print('Verified Ascent continuation and planned Unroll selection', flush=True)
    if not run or not negative('Sequence', *proof, guard):
        return
    # The separately supervised Unroll controller alone may select this attempt.
    while not os.path.lexists(after/'selection.json'):
        guard()
        time.sleep(20)
    guard()
    if negative('Unroll', *summit.contract(folder, receipt, instance, after), guard):
        guard()
        summit.launch(folder, receipt, instance, tools, after, run=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('--after', type=Path, required=True)
    cli.add_argument('--receipt', type=Path, required=True)
    cli.add_argument('--instance', type=int, required=True)
    cli.add_argument('--ssm-tools', dest='tools', type=Path, required=True)
    cli.add_argument('--run', action='store_true')
    watch(**vars(cli.parse_args()))
