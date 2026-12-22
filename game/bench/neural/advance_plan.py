"""E1442. Continue the four Traverse optimizers at unchanged rates for 240 rounds.

After the E1343 report and parent manifest are pinned, use
advance_plan.py E1343_ATTEMPT --preview --deals before sealing.
"""
import argparse
from itertools import pairwise
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ascent_registration as ascent
import cadence_registration as cadence
import summit_registration as summit
import outlook_registration as outlook
import cloud_queue
from index_replicates import fingerprint
import queue_advance as worker
from queue_advance import MODULES, EXE, SIM, SEEDS, WORKLOADS, ROUNDS, MID, PAST, PAST_SHA, job, scripts
import relay_plan as source
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
import sequence_registration as sequence
import traverse_plan as predecessor
import sustained_operator
import advance_parents as parents
import advance_referee as referee
import advance_registration as registration
from advance_registration import REGISTRATIONS
import advance_rule as adapter
import unroll_registration as unroll


TARGET = Path('.neural/cloud-advance-e1442')
BINARY = Path('.neural/linux-e1390/trace7-sim')
WORKERS = (*source.WORKERS[:2], *cloud_queue.ADVANCE_WORKERS, *source.WORKERS[2:])
PLAN = 'b5e56d6640f79bba627a05ecb3d06e496e842478ff31c4ef52b4ee2952c1f3b9'
LAUNCH = 'a6158b0bd78931c3710196bf9ce67fa9d7e2da108774e643617bcb9503fecc62'


def check_registration():
    # The two planning waves share Traverse's workload. Outlook took
    # the next 40 rounds. Carry only the ordinary optimizers forward.
    prior = (ascent, sequence, unroll, summit, cadence, predecessor.registration, outlook)
    require(all(left.START + left.ROUNDS == right.START for left, right in pairwise((*prior, registration)))
            and (registration.START, registration.ROUNDS, registration.MID) == (4272, 240, 120)
            and (ROUNDS, MID) == (registration.ROUNDS, registration.MID),
            'Changed Advance registration order')
    seeds = {seed for pair in SEEDS.values() for seed in pair}
    workloads = set(WORKLOADS.values())
    require(tuple(SEEDS) == tuple(parents.ORIGINS) and SEEDS == registration.SEEDS
            and WORKLOADS == registration.WORKLOADS and len(seeds) == len(workloads) == 4
            and all(seeds.isdisjoint(pair) for course in prior for pair in course.SEEDS.values())
            and all(workloads.isdisjoint(course.WORKLOADS.values()) for course in prior),
            'Repeated or changed Advance streams')


check_registration()
api = sustained_operator.assembly(sys.modules[__name__])
jobs, paths, assemble, verify = api.jobs, api.paths, api.assemble, api.verify
_sealed, course, script_pins = api.sealed, api.course, api.script_pins


def build(attempt=None, check=False, deals=False, *, preview=False):
    check_registration()
    require(parents.REPORT and parents.PARENTS and parents.PARENTS == adapter.PARENTS,
            'Expected verified Traverse terminal evidence')
    require(preview or (PLAN and LAUNCH), 'Expected a reviewed Advance preview')
    return api.build(attempt, check, deals, preview=preview)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
