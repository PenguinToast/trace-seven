"""E1351. Compare ordinary credit to a two-round blend at Runner openings.

Review outlook_rule.review(SUMMIT_ATTEMPT) after the full Summit handoff.
After pinning PARENTS, run outlook_plan.py SUMMIT_ATTEMPT --preview --deals
from operator game/ before setting PLAN and LAUNCH.
"""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from index_replicates import fingerprint
import cloud_queue
import outlook_referee as referee
import outlook_registration as registration
from outlook_registration import REGISTRATIONS
import outlook_rule as adapter
import traverse_parents as handoff
import traverse_registration as previous
from queue_outlook import (EXE, SIM, REFEREE, PAST, PAST_SHA, MODULES, SEEDS, LANES, TREATMENT,
                           WORKLOADS, ROUNDS, MID, job, scripts)
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import tempo_plan as paired

TARGET = Path('.neural/cloud-outlook-e1351')
BINARY = Path('.neural/linux-e1147/trace7-sim')
WORKERS = (*paired.source.WORKERS[:2], *cloud_queue.OUTLOOK_WORKERS, *paired.source.WORKERS[2:])
PLAN = 'c938696e2c7011c49482a664b0a67db20622a2c587328fddb38ee10faab8cdcf'
LAUNCH = '54754721a19c47b37261e6bc0ce828f98ea8a30ddd14fd161cddda4bb82edc0c'
parents = adapter


def check_pairing():
    require(REFEREE == referee.SCRIPTS and (ROUNDS, MID) == (40, 16)
            and registration.START == previous.START + previous.ROUNDS == 4232,
            'Changed Outlook protocol or reserved rounds')
    require(SEEDS == {'outlook-a': (2053, 2053), 'outlook-b': (2063, 2063)}
            and TREATMENT == {'outlook-a': 1, 'outlook-b': 0}
            and all(set(pair).isdisjoint(earlier) for pair in SEEDS.values() for earlier in previous.SEEDS.values())
            and set(WORKLOADS.values()).isdisjoint(previous.WORKLOADS.values()),
            'Changed Outlook pair order or repeated chance stream')


check_pairing()

paths = _bind(paired.paths, SEEDS=SEEDS)
jobs = _bind(paired.jobs, paths=paths, job=job, EXE=EXE)
overlay = _bind(paired.overlay, parents=parents, referee=referee, MODULES=MODULES,
                EXE=EXE, SIM=SIM, BINARY=BINARY, registration=registration,
                adapter=adapter, paths=paths, scripts=scripts)
_read_course = _bind(paired._read_course, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE, SIM=SIM,
                     registration=registration)
_read = _bind(paired._read, _read_course=_read_course, referee=referee)


def _sealed(root):
    result, course, pins = _read(root)
    require(PLAN and LAUNCH and (result['plan'], result['launch']) == (PLAN, LAUNCH)
            and result['origins'] == adapter.PARENTS, 'Unsealed Outlook package')
    return result, course, pins


course = _bind(paired.course, _sealed=_sealed)
script_pins = _bind(paired.script_pins, _sealed=_sealed)
verify = _bind(paired.verify, SEEDS=SEEDS, ROUNDS=ROUNDS, WORKLOADS=WORKLOADS,
               registration=registration, __name__=__name__)
assemble = _bind(paired.assemble, SEEDS=SEEDS, overlay=overlay, jobs=jobs, _read=_read)
_build = _bind(paired.build, TARGET=TARGET, parents=parents, assemble=assemble, _read=_read,
               _sealed=_sealed, verify=verify)


def build(attempt=None, check=False, deals=False, *, preview=False):
    check_pairing()
    require(handoff.REPORT and handoff.PARENTS and parents.PARENTS, 'Missing reviewed Summit parents')
    require(preview or (PLAN and LAUNCH), 'Missing reviewed Outlook preview')
    return _build(attempt, check, deals, preview=preview)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
