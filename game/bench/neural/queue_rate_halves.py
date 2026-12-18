"""Run the immutable Rate B/C trainer, then score both committed halfway policies.

The additional panels use the same cached controls and development openings.
They execute after all training and endpoint evaluation. A restore from a
partial archive regenerates all six panels from the verified checkpoints.
"""
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_rate


def midpoint_panels(trial, args):
    if (args.rate != 'scratch' or args.iterations != 32 or not args.run_history
            or args.validate or args.smoke or not args.control_cache):
        raise ValueError('Expected a 32-round Scratch rate pair with shared controls')
    for arm in ('control', 'higher'):
        folder = args.directory / arm
        checkpoint = folder / '0015.pt'
        marker = json.loads((folder / '0015.ready.json').read_bytes())
        expected = marker['files']['.pt']
        if trial.digest(checkpoint) != expected:
            raise ValueError('Uncommitted midpoint weights')
        trial.evaluate_candidate(args, arm + '-mid', checkpoint, 'v6-pass')
        if trial.digest(checkpoint) != expected:
            raise ValueError('Midpoint weights changed during scoring')


def main(argv):
    if (argv[-1:] != ['--rate-halves'] or argv.count('--rate-halves') != 1
            or argv.count('--iterations') != 1 or argv[argv.index('--iterations')+1] != '32'
            or queue_rate.driver.queue.digest(Path(argv[0])) != queue_rate.REPLICATION_TRIAL):
        raise ValueError('Expected the pinned Rate replication with midpoint evaluation')
    # queue_rate checks the worker and trial pins before importing either.
    # It also owns every training subprocess, including on recovery.
    queue_rate.main(argv[:-1])
    import native_trial as trial
    midpoint_panels(trial, trial.arguments(argv[1:-1]))


if __name__ == '__main__':
    main(sys.argv[1:])
