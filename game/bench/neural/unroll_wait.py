"""E1288. Wait locally for Sequence before even selecting an Unroll attempt.

Without --run, check inputs and exit. On a positive screen, leave both
devices free for replication. Only the normal Unroll controller can claim.
"""
import argparse
import json
import os
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import unroll_follow as unroll


def watch(folder, receipt, instance, tools, after, *, run=False):
    lease = json.loads(regular(receipt).read_bytes())
    args = folder, receipt, instance, tools, after
    unroll.launch(*args, run=False)
    if not run:
        return
    proof, reader = unroll.contract(folder, receipt, instance, after)
    print('Waiting for verified Sequence screen on', instance, flush=True)
    while True:
        unroll.prior.safe(receipt, lease, instance)
        require(not any(folder.parent.glob('attempt-*')), 'Another Unroll attempt appeared')
        if os.path.lexists(proof):
            break
        time.sleep(20)

    result = json.loads(regular(proof).read_bytes())
    passes = result['replication']['passes']
    require(type(passes) is bool, 'Invalid Sequence screen')
    if passes:
        unroll.prior.verify_prior(proof, reader)
        print('Sequence passed. Replicate before Unroll.', flush=True)
        return
    # launch re-reads the pinned assignment, reproduces the full report
    # and requires a negative decision before standalone creates a folder.
    unroll.launch(*args, run=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('--after', type=Path, required=True)
    cli.add_argument('--receipt', type=Path, required=True)
    cli.add_argument('--instance', type=int, required=True)
    cli.add_argument('--ssm-tools', dest='tools', type=Path, required=True)
    cli.add_argument('--run', action='store_true')
    watch(**vars(cli.parse_args()))
