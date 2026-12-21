"""E1201. Continue the four E1148 endpoints with unchanged learning recipes.

Use grow_plan.py E1148_ATTEMPT --preview --deals before sealing.
Preserve the E1147 simulator, two passes, four optimizer histories,
lane-specific rates and independent TypeScript verification.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sustain_plan as predecessor
import cloud_queue
import credit_live_plan as stage
from index_replicates import fingerprint
from queue_grow import MODULES, EXE, SIM, SEEDS, WORKLOADS, ROUNDS, MID, PAST, PAST_SHA, job, scripts
import relay_plan as source
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import grow_parents as parents
import grow_referee as referee
import grow_registration as registration
from grow_registration import REGISTRATIONS
import grow_rule as adapter


TARGET = Path('.neural/cloud-grow-e1201')
BINARY = Path('.neural/linux-e1147/trace7-sim')
WORKERS = (*source.WORKERS[:2], *cloud_queue.GROW_WORKERS, *source.WORKERS[2:])
PLAN = '490703cff146879617af285e7d2a7474739df28602591bfa3e98d1c205b46550'
LAUNCH = '36cec8efe6bf52fc3c3b9313440adba97700fd63b273611b4cdcd71b0ccc8dd9'

# Keep the ordinary E964 builder, E859 template, rival and two-pass learner.
jobs = _bind(source.jobs, job=job, SEEDS=SEEDS, EXE=EXE)
paths = _bind(source.paths, SEEDS=SEEDS)
overlay = _bind(stage.overlay, parent_plan=predecessor, parents=parents, BINARY=BINARY, SIM=SIM,
                EXE=EXE, paths=paths, scripts=scripts, registration=registration, adapter=adapter,
                MODULES=MODULES, referee=referee)
_read_course = _bind(source._read_course, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE, SIM=SIM,
                     registration=registration, REFERENCE=REFERENCE)
_read_inputs = _bind(source._read, _read_course=_read_course)
_read = _bind(stage._read, _read_inputs=_read_inputs, referee=referee)
assemble = _bind(source.assemble, SEEDS=SEEDS, overlay=overlay, jobs=jobs, _read=_read)
_verify = _bind(source.verify, REFERENCE=REFERENCE, registration=registration, REGISTRATIONS=REGISTRATIONS,
                WORKLOADS=WORKLOADS, __name__=__name__)
verify = _bind(stage.verify, referee=referee, _verify=_verify)


def _sealed(root):
    result, course, pins = _read(root)
    require(PLAN and LAUNCH and (result['plan'], result['launch']) == (PLAN, LAUNCH)
            and result['origins'] == adapter.PARENTS, 'Unverified E1201 package or E1148 parents')
    return result, course, pins


course = _bind(stage.course, _sealed=_sealed)
script_pins = _bind(stage.script_pins, _sealed=_sealed)
build = _bind(source.build, TARGET=TARGET, parents=parents, assemble=assemble, _read=_read,
              _sealed=_sealed, verify=verify)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
