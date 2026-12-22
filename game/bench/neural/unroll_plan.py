"""E1278. Runner recurrent boundaries on E1239 Reach parents, matched within each device.

Run unroll_plan.py REACH_ATTEMPT --preview --deals from operator game/.
"""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from index_replicates import fingerprint
import cloud_queue
import unroll_referee as referee
import unroll_registration as registration
from unroll_registration import REGISTRATIONS
import unroll_rule as adapter
parents = adapter
from queue_unroll import (EXE, SIM, REFEREE, PAST, PAST_SHA, MODULES, SEEDS, LANES, TREATMENT,
                       WORKLOADS, ROUNDS, MID, job, scripts)
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import tempo_plan as paired

TARGET = Path('.neural/cloud-unroll-e1278')
BINARY = Path('.neural/linux-e1147/trace7-sim')
WORKERS = (*paired.source.WORKERS[:2], *cloud_queue.UNROLL_WORKERS, *paired.source.WORKERS[2:])
PLAN = '2c2bdaad2ff492caec69525405417629e480483d01f6c17836347fa512f7b13b'
LAUNCH = '1f8f792ea4556318c5d8209073a7d0d7a990022c13f207242462cd5d6e0a9532'

require(REFEREE == referee.SCRIPTS, 'Unroll referee pin does not match worker')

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
            and result['origins'] == adapter.PARENTS, 'Unsealed unroll package')
    return result, course, pins


course = _bind(paired.course, _sealed=_sealed)
script_pins = _bind(paired.script_pins, _sealed=_sealed)
verify = _bind(paired.verify, SEEDS=SEEDS, ROUNDS=ROUNDS, WORKLOADS=WORKLOADS,
               registration=registration, __name__=__name__)
assemble = _bind(paired.assemble, SEEDS=SEEDS, overlay=overlay, jobs=jobs, _read=_read)
build = _bind(paired.build, TARGET=TARGET, parents=parents, assemble=assemble, _read=_read,
              _sealed=_sealed, verify=verify)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
