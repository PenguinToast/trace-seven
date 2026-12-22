"""E1304. Replicate only after a verified positive Sequence screen."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import stitch_follow
import peer_follow as peer
import sequence_results as previous
import response_follow as prior
import cadence_plan as plan
import cadence_results
import cadence_space as storage
import stream_follow as follow
import stream_space as space


ATTEMPT = 'attempt-669c543047674898a2cf26d48834e792'
SELECTION = 'f66155a24ffaa1f70210a9acd07df0a6478e10e2b53f6fcc5c71e16258359821'


def decision(proof, reader):
    result = json.loads(regular(proof).read_bytes())
    computed = reader(proof.parent)
    require(json.dumps(result, sort_keys=True, allow_nan=False) ==
            json.dumps(computed, sort_keys=True, allow_nan=False), 'Changed predecessor evidence')
    require(result['replication']['passes'] is True, 'Cadence requires a positive Sequence screen')


def recheck_origins(origin, spec, parents):
    """The preview and build independently reconstructed all Reach updates.

    Check the same immutable evidence by content for each launch and
    reattachment. No memoized path or timestamp can authorize new bytes.
    """
    from hashlib import file_digest
    from heads_replicates import receipts
    from ascent_parents import REPORT
    published = receipts(origin/'campaign.log', origin, study=spec)
    require(plan.digest(regular(origin/'reach.verified.json').read_bytes()) == REPORT
            and len(parents) == len(published) == 2
            and {p['job']: p['archive'] for p in parents.values()} == published,
            'Wrong Reach report or terminal receipts')
    for job, digest in published.items():
        with regular(origin/(job+'.tar.gz')).open('rb') as archive:
            require(file_digest(archive, 'sha256').hexdigest() == digest, 'Changed Reach archive')


def inputs():
    source = stitch_follow.reach_results
    origin = source.plan.TARGET.absolute()/stitch_follow.ATTEMPT
    require(follow.d.digest(regular(origin/'selection.json')) == stitch_follow.SELECTION
            and plan.build(check=True)['launch'] == plan.LAUNCH,
            'Changed Cadence comparison or Reach lineage')
    sealed, course, _ = plan._sealed(plan.TARGET)
    expected = source.protocol()
    old = source.plan._sealed(origin.parent)[0]
    require(old['launch'] == expected.launch and old['plan'] == expected.manifest
            and sealed['origins'] == plan.parents.PARENTS, 'Different frozen source')
    recheck_origins(origin, expected, course.parents)


def contract(folder, receipt, instance, after):
    require(folder.parent == plan.TARGET.absolute() and folder.resolve() == folder
            and after == previous.plan.TARGET.absolute()/ATTEMPT and after.resolve(strict=True) == after
            and receipt.resolve(strict=True) == receipt and instance == space.shared_failed.INSTANCE,
            'Wrong Cadence handoff')
    pinned = follow.predecessor(folder, receipt, instance, after)
    require(pinned['sha256'] == SELECTION and pinned['plan'] == previous.protocol().launch,
            'Changed Sequence assignment')
    storage.check_bases(follow.check_bases(folder, receipt, instance, after, pinned))
    storage.previous_cleanup(after)
    return after/'sequence.verified.json', previous.report


def gate(folder, receipt, key, instance, after):
    require(key == plan.LAUNCH, 'Wrong Cadence plan')
    proof, reader = contract(folder, receipt, instance, after)
    inputs()
    decision(proof, reader)
    lease = json.loads(regular(receipt).read_bytes())
    prior.safe(receipt, lease, instance)
    if not (folder/'claimed.json').exists():
        require(peer.admit('cadence', receipt, lease), 'Cadence admission expired')


def launch(folder, receipt, instance, tools, after, *, run=False, resume_wait=False):
    require(cadence_results.protocol().launch == plan.LAUNCH, 'Missing Cadence reader')
    decision(*contract(folder, receipt, instance, after))
    publish = follow.terminal_reporter(folder)
    if prior.standalone(folder, receipt, instance, tools, after, run=run, resume_wait=resume_wait,
                        group='cadence', key=plan.LAUNCH, validate=inputs, predecessor=contract):
        result = publish()
        print('Verified Cadence training', result['games'], flush=True)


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
