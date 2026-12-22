"""E1304. Matched Runner order head on the two lower-rate Reach endpoints.

Use cadence_plan.py REACH_ATTEMPT --preview --deals in operator game/.
"""
import argparse
import json
from pathlib import Path
import sys
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from index_replicates import fingerprint
import cloud_queue
import sequence_plan as first
import cadence_parents as parents
import cadence_referee as referee
import cadence_registration as registration
from cadence_registration import REGISTRATIONS
import cadence_rule as adapter
from queue_cadence import (EXE, SIM, REFEREE, PAST, PAST_SHA, MODULES, EXTRA, OVERLAY, SEEDS, LANES,
                           TREATMENT, WORKLOADS, ROUNDS, MID, job, scripts)
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import tempo_plan as paired


TARGET = Path('.neural/cloud-cadence-e1304')
BINARY = Path('.neural/linux-e1147/trace7-sim')
WORKERS = (*paired.source.WORKERS[:2], *cloud_queue.CADENCE_WORKERS, *paired.source.WORKERS[2:])
PLAN = '50c30735d9de81756d2c121bc5aed730897a406ef60ccbfbb8b6ac7d2072268f'
LAUNCH = '8250e0974ccb782ba15f2280683ae34a096d0b8c7cef16e1318f8eca955fda00'

require(REFEREE == referee.SCRIPTS, 'Cadence referee mismatch')

stage = _bind(first.stage, referee=referee)

# Ship training-only dependencies without importing torch on the trusted operator.
learner = (*MODULES, *(SimpleNamespace(__file__=HERE/file) for file in EXTRA))
paths = _bind(paired.paths, SEEDS=SEEDS)
jobs = _bind(paired.jobs, paths=paths, job=job, EXE=EXE)
overlay = _bind(paired.overlay, parents=parents, referee=SimpleNamespace(stage=stage), MODULES=learner,
                EXE=EXE, SIM=SIM, BINARY=BINARY, registration=registration,
                adapter=adapter, paths=paths, scripts=scripts)
_read_course = _bind(paired._read_course, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE, SIM=SIM,
                     registration=registration)
_read = _bind(paired._read, _read_course=_read_course, referee=referee)


def _sealed(root):
    result, course, pins = _read(root)
    require(PLAN and LAUNCH and (result['plan'], result['launch']) == (PLAN, LAUNCH)
            and result['origins'] == adapter.PARENTS, 'Unsealed Cadence package')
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
