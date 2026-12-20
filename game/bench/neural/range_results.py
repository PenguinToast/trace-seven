"""E712. Verify the four independent continuations of E542 A0 and B1.

From game/ run python -IB bench/neural/range_results.py ATTEMPT [--controller LOG].
Use the E542 two-pass coverage, sparse checkpoint proofs and paired development
comparisons with the new parent, chance stream and registration commitments.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bounded_replicates import RANGE_ROOT
from dual_report import require
import range_parents
import range_rate
import span_parents
import span_results as span


SEEDS = {'range-a': (1061, 1063), 'range-b': (1069, 1087)}
REGISTRATIONS = 'b8464a359945598a25917c1d132861d9cc25ae393c148ce41037f259833823e7'
RANGE = span.Continuation(RANGE_ROOT, SEEDS, range_parents, range_rate, 'the selected E542 A0 and B1 endpoints')


def protocol():
    import range_plan as plan
    import queue_tiling
    require((plan.EXE, plan.SIM) == (queue_tiling.EXE, queue_tiling.SIM), 'Changed E599 simulator')
    spec = span.checked_protocol(plan, RANGE, REGISTRATIONS)
    for slot, (job, source) in enumerate(zip(SEEDS, span.SEEDS, strict=True)):
        parent = range_parents.PARENTS[job]
        require((parent['job'], parent['lane'], parent['seed'], parent['update'], parent['initial']) ==
                (source, slot, span.SEEDS[source][slot], span.ROUNDS, span_parents.PARENTS[source]['checkpoint']),
                'Expected E542 A0 and B1 endpoints')
    return spec


def terminal(path, job, files, hashes):
    from cloud_queue import window_validator
    require(job['name'] in SEEDS, 'Unexpected range archive')
    manifest = window_validator(job).validate(path, job, terminal=True)
    return span.commitments(job, files, hashes, manifest, study=RANGE)


def report(attempt, controller=None):
    import range_plan as plan
    return span.read(attempt, controller, plan, protocol(), RANGE, terminal)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
