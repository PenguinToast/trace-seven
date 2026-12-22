"""E1343. Continue the four Summit optimizers at unchanged rates for 240 rounds.

After the E1293 report and parent manifest are pinned, use
traverse_plan.py E1293_ATTEMPT --preview --deals before sealing.
"""
import argparse
from itertools import pairwise
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ascent_registration as ascent
import cadence_registration as cadence
import cloud_queue
from index_replicates import fingerprint
import queue_traverse as worker
from queue_traverse import MODULES, EXE, SIM, SEEDS, WORKLOADS, ROUNDS, MID, PAST, PAST_SHA, job, scripts
import relay_plan as source
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
import sequence_registration as sequence
import summit_plan as predecessor
import sustained_operator
import traverse_parents as parents
import traverse_referee as referee
import traverse_registration as registration
from traverse_registration import REGISTRATIONS
import traverse_rule as adapter
import unroll_registration as unroll


TARGET = Path('.neural/cloud-traverse-e1343')
BINARY = Path('.neural/linux-e1147/trace7-sim')
WORKERS = (*source.WORKERS[:2], *cloud_queue.TRAVERSE_WORKERS, *source.WORKERS[2:])
PLAN = '5a69f5a184325c760d25891cc032d10571e8d60fe8e580b5c867b04fa5e2771b'
LAUNCH = 'ab8c7c7f4804b5960e687899cccbcd1be41d7b4107a958c69b7c396c57ae3b49'


def check_registration():
    # Reserve in deal order. Cadence ran before Unroll and Summit, but
    # consumed the 40 rounds immediately after the Summit reservation.
    prior = (ascent, sequence, unroll, predecessor.registration, cadence)
    require(all(left.START + left.ROUNDS == right.START for left, right in pairwise((*prior, registration)))
            and (registration.START, registration.ROUNDS, registration.MID) == (3992, 240, 120)
            and (ROUNDS, MID) == (registration.ROUNDS, registration.MID),
            'Changed Traverse registration order')
    seeds = {seed for pair in SEEDS.values() for seed in pair}
    workloads = set(WORKLOADS.values())
    require(tuple(SEEDS) == tuple(parents.ORIGINS) and SEEDS == registration.SEEDS
            and WORKLOADS == registration.WORKLOADS and len(seeds) == len(workloads) == 4
            and all(seeds.isdisjoint(pair) for course in prior for pair in course.SEEDS.values())
            and all(workloads.isdisjoint(course.WORKLOADS.values()) for course in prior),
            'Repeated or changed Traverse streams')


check_registration()
api = sustained_operator.assembly(sys.modules[__name__])
jobs, paths, assemble, verify = api.jobs, api.paths, api.assemble, api.verify
_sealed, course, script_pins = api.sealed, api.course, api.script_pins


def build(attempt=None, check=False, deals=False, *, preview=False):
    check_registration()
    require(parents.REPORT and parents.PARENTS and parents.PARENTS == adapter.PARENTS,
            'Expected verified Summit terminal evidence')
    require(preview or (PLAN and LAUNCH), 'Expected a reviewed Traverse preview')
    return api.build(attempt, check, deals, preview=preview)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
