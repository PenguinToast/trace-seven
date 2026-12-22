"""E1314. Keep the unchanged Ascent continuation behind the two fresh tests.

A positive decision leaves the worker free for replication. Waiting neither
writes a selection nor claims the instance. Only the authenticated Unroll
assignment following Cadence can use this route.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_cadence as unroll
import after_unroll_space as storage
from checkpoint_window import regular, require
import summit_follow as summit
from summit_follow import decision, follow, inputs, plan, prior
from summit_wait import negative


ATTEMPT = 'attempt-e5b24acedcd04a16b90a16b80d134292'
SELECTION = '1c2ea124c8102e8353bd2f390a6799a0145455511478d8b978356b9c54e60c7d'


def contract(folder, receipt, instance, after):
    proof = summit.handoff(folder, receipt, instance, after, ATTEMPT, SELECTION, storage)
    cadence = unroll.previous.plan.TARGET.absolute()/unroll.ATTEMPT
    path, reader = unroll.contract(after, receipt, instance, cadence)
    # Rebuild the same result that the Unroll handoff consumed. Check the
    # sign again on dispatch, even when bypassing the optional waiter.
    require(unroll.decision(path, reader) is False,
            'Replicated Cadence takes priority over Summit')
    return proof


def gate(folder, receipt, key, instance, after):
    summit.admit(folder, receipt, key, instance, after, contract, storage)


def watch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    lease = json.loads(regular(receipt).read_bytes())

    def guard():
        prior.safe(receipt, lease, instance)
        require(not any(p != folder or not resume_wait for p in folder.parent.glob('attempt-*'))
                and list(after.parent.glob('attempt-*')) == [after],
                'Another Summit or Unroll attempt appeared')

    guard()
    proof = contract(folder, receipt, instance, after)
    inputs()
    follow.selection(folder, receipt, plan.LAUNCH, instance)
    print('Verified Cadence decision, Unroll assignment and Ascent continuation', flush=True)
    if run and negative('Unroll', *proof, guard):
        guard()
        summit.start(folder, receipt, instance, tools, after, contract, run=True, resume_wait=resume_wait)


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
