"""E1174. Routed and dense actor timing with unchanged audited two-pass learning.

Run route_plan.py SWEEP_ATTEMPT --preview --deals from operator game/.
"""
import argparse
from types import SimpleNamespace
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from index_replicates import fingerprint
import cloud_queue
from checkpoint_window import regular
import route_gate
import routed_trial
import route_parents as parents
import route_referee as referee
import route_registration as registration
from route_registration import REGISTRATIONS
import route_rule as adapter
from queue_route import (EXE, SIM, PAST, PAST_SHA, MODULES, SEEDS, LANES, TREATMENT,
                       WORKLOADS, ROUNDS, MID, job, scripts, ROUTING)
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import tempo_plan as paired

TARGET = Path('.neural/cloud-route-e1174')
BINARY = Path('.neural/linux-e1147/trace7-sim')
WORKERS = (*paired.source.WORKERS[:2], *cloud_queue.ROUTE_WORKERS, *paired.source.WORKERS[2:])
PLAN = '3883d0aa332e3d68f4e441fe5a90c04a95abe247dadb8770aca1f56d7491e3bb'
LAUNCH = 'b8b35d519ab70e32c9653d2b279a7cdb71be3bd2d3c44c074f7290c38fb1cc3a'

paths = _bind(paired.paths, SEEDS=SEEDS)
jobs = _bind(paired.jobs, paths=paths, job=job, EXE=EXE)
# Stage the six pinned modules without importing their GPU dependencies.
EXTRA = tuple(SimpleNamespace(__file__=str(HERE/name)) for name in ROUTING)
LIBRARY = Path('.neural/route-e1112/libactor_route.so')
_overlay = _bind(paired.overlay, parents=parents, referee=referee, MODULES=MODULES+EXTRA,
                 EXE=EXE, SIM=SIM, BINARY=BINARY, registration=registration,
                 adapter=adapter, paths=paths, scripts=scripts)
_read_course = _bind(paired._read_course, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE, SIM=SIM,
                     registration=registration)
_inputs = _bind(paired._read, _read_course=_read_course, referee=referee)


def overlay(folder, manifest, blobs):
    base, expected = _overlay(folder, manifest, blobs)
    path = route_gate.LIBRARY
    binary = regular(LIBRARY).read_bytes()
    require(path.as_posix() not in expected and digest(binary) == route_gate.PIN == routed_trial.ROUTER,
            'Changed sealed route library')
    with (folder/path).open('xb') as out:
        out.write(binary)
    return base, expected | {path.as_posix(): digest(binary)}


def _read(root):
    result = _inputs(root)
    files = read_plan(root)[2]
    require(ROUTING == routed_trial.SOURCES and files.get(route_gate.LIBRARY.as_posix())
            == routed_trial.ROUTER == route_gate.PIN and SIM == routed_trial.ACTOR
            and files.get('.neural/libframe_offsets.so') == routed_trial.DECODER
            and len(set(v for pair in SEEDS.values() for v in pair)) == 4, 'Unrecognized E1158 inputs')
    return result


def _sealed(root):
    result, course, pins = _read(root)
    require(PLAN and LAUNCH and (result['plan'], result['launch']) == (PLAN, LAUNCH)
            and result['origins'] == adapter.PARENTS, 'Unsealed route package')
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
