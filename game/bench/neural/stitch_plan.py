"""E1259. Runner recurrent boundaries on E1201 Grow parents, matched within each device.

Run stitch_plan.py GROW_ATTEMPT --preview --deals from operator game/.
"""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from index_replicates import fingerprint
import cloud_queue
import stitch_parents as parents
import stitch_referee as referee
import stitch_registration as registration
from stitch_registration import REGISTRATIONS
import stitch_rule as adapter
from queue_stitch import (EXE, SIM, REFEREE, PAST, PAST_SHA, MODULES, SEEDS, LANES, TREATMENT,
                       WORKLOADS, ROUNDS, MID, job, scripts)
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import tempo_plan as paired

TARGET = Path('.neural/cloud-stitch-e1259')
BINARY = Path('.neural/linux-e1147/trace7-sim')
WORKERS = (*paired.source.WORKERS[:2], *cloud_queue.STITCH_WORKERS, *paired.source.WORKERS[2:])
PLAN = '39d37fb87b3d68db2fa31525b016c0efeef85164ca544a82b37adef7317d5acb'
LAUNCH = '9e7932f7409c6c086aec44dd0dd819987fdfbff722466e0c1dddbc9bd2aed05e'

require(REFEREE == referee.SCRIPTS, 'Stitch referee pin does not match worker')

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
            and result['origins'] == adapter.PARENTS, 'Unsealed stitch package')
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
