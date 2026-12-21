"""E1165. Delayed Runner credit on E1100 parents, matched within each device.

Run lag_plan.py SWEEP_ATTEMPT --preview --deals from operator game/.
"""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from index_replicates import fingerprint
import cloud_queue
import lag_parents as parents
import lag_referee as referee
import lag_registration as registration
from lag_registration import REGISTRATIONS
import lag_rule as adapter
from queue_lag import (EXE, SIM, PAST, PAST_SHA, MODULES, SEEDS, LANES, TREATMENT,
                       WORKLOADS, ROUNDS, MID, job, scripts)
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import tempo_plan as paired

TARGET = Path('.neural/cloud-lag-e1165')
BINARY = Path('.neural/linux-e1147/trace7-sim')
WORKERS = (*paired.source.WORKERS[:2], *cloud_queue.LAG_WORKERS, *paired.source.WORKERS[2:])
PLAN = 'e9af611005b30b72b0f33d1c8f0dc8fd7fdd05fdf66eff27eeeb5082793e7908'
LAUNCH = '267ae3767418adc0fe9ed1ac14aafe5f980d1bebf34c3937491f498567451926'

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
            and result['origins'] == adapter.PARENTS, 'Unsealed lag package')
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
