"""E1505. Unchanged two-pass continuation after Advance finishes.

Use voyage_plan.py ADVANCE_ATTEMPT --preview --deals after reviewing
the completed Advance report and optimizer manifest. Seal separately.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import advance_plan as predecessor
import cloud_queue
from index_replicates import fingerprint
import queue_voyage as worker
from queue_voyage import MODULES, EXE, SIM, SEEDS, WORKLOADS, ROUNDS, MID, PAST, PAST_SHA, job, scripts
import relay_plan as source
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
import sustained_operator
import voyage_parents as parents
import voyage_referee as referee
import voyage_registration as registration
from voyage_registration import REGISTRATIONS
import voyage_rule as adapter


TARGET = Path('.neural/cloud-voyage-e1505')
BINARY = predecessor.BINARY
WORKERS = (*source.WORKERS[:2], *cloud_queue.VOYAGE_WORKERS, *source.WORKERS[2:])
PLAN = 'a32aaf079e530273c691e8a0d36de59f69fbd07db3ab99534338e7680759ca81'
LAUNCH = '03b68355c8f42c266423804b29329d85d14b87f8aa3aa9aa5ba2d73acbc66bd9'


def check_registration():
    predecessor.check_registration()
    catalog = registration.Catalog
    require(predecessor.registration.START + predecessor.ROUNDS == catalog.START == 4512
            and registration.START == catalog.START + catalog.ROUNDS == 4514
            and (ROUNDS, MID) == (registration.ROUNDS, registration.MID) == (240, 120),
            'Changed Advance or E1466 allocation')
    seeds = {seed for pair in SEEDS.values() for seed in pair}
    require(tuple(SEEDS) == tuple(parents.ORIGINS) == cloud_queue.VOYAGE
            and SEEDS == registration.SEEDS and WORKLOADS == registration.WORKLOADS
            and len(seeds) == len(set(WORKLOADS.values())) == 4
            and min(seeds) > max(s for pair in predecessor.SEEDS.values() for s in pair)
            and set(WORKLOADS.values()).isdisjoint(predecessor.WORKLOADS.values()),
            'Repeated stream or wrong assignment')


check_registration()
api = sustained_operator.assembly(sys.modules[__name__])
jobs, paths, assemble, verify = api.jobs, api.paths, api.assemble, api.verify
_sealed, course, script_pins = api.sealed, api.course, api.script_pins


def build(attempt=None, check=False, deals=False, *, preview=False):
    check_registration()
    require(parents.REPORT and parents.PARENTS and parents.PARENTS == adapter.PARENTS,
            'Expected verified Advance terminal evidence')
    require(preview or (PLAN and LAUNCH), 'Expected a reviewed Voyage preview')
    return api.build(attempt, check, deals, preview=preview)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
