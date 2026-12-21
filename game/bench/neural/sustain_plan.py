"""E1148. Repeat the direct verifier crossover on all four E1100 endpoints.

Use sustain_plan.py E1100_ATTEMPT --preview --deals before pinning the
package. Age supplies only the handoff. E1147 supplies the tested simulator.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sweep_plan as predecessor
import cloud_queue
import credit_live_plan as stage
from index_replicates import fingerprint
from queue_sustain import MODULES, EXE, SIM, SEEDS, WORKLOADS, ROUNDS, MID, PAST, PAST_SHA, job, scripts
import relay_plan as source
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import sustain_parents as parents
import sustain_referee as referee
import sustain_registration as registration
from sustain_registration import REGISTRATIONS
import sustain_rule as adapter


TARGET = Path('.neural/cloud-sustain-e1148')
BINARY = Path('.neural/linux-e1147/trace7-sim')
WORKERS = (*source.WORKERS[:2], *cloud_queue.SUSTAIN_WORKERS, *source.WORKERS[2:])
PLAN = '7a2309354c7111093e8ab460770eebd5cd023cf342fdd9422909facd3dd59dfb'
LAUNCH = 'b5fce631bb810e76dcbc350856ed1ba0affb67d6640dfc4c784ad56488b557b6'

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
            and result['origins'] == adapter.PARENTS, 'Unverified E1148 package or E1100 parents')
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
