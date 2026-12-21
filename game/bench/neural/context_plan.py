"""E1047. Matched Scratch learning with controlled Runner title variety.

Run context_plan.py CREDIT_ATTEMPT --preview --deals from the operator
game directory before sealing. The only registered study inputs are the
two training tables. The evaluation rules and control field stay frozen.
"""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular
from index_replicates import fingerprint
import cloud_queue
import context_parents as parents
import context_referee as referee
import context_schedule as registration
from context_schedule import REGISTRATIONS, OTHER_PATH
import context_rule as adapter
from queue_context import (EXE, SIM, PAST, PAST_SHA, MODULES, SEEDS, LANES, TREATMENT,
                           WORKLOADS, ROUNDS, MID, job, scripts)
from relay_plan import PREFIX, TABLE, REFERENCE, FROZEN, read_plan, members, digest, require
from segment_plan import control_reference
from span_window import _bind
import tempo_plan as paired

TARGET = Path('.neural/cloud-context-e1047')
BINARY = Path('.neural/linux-e1007/trace7-sim')
WORKERS = (*paired.source.WORKERS[:2], *cloud_queue.CONTEXT_WORKERS, *paired.source.WORKERS[2:])
PLAN = 'c08a9bf105ad5550a2a5de5a0f47c319925a42ab929c25e548f20bdb4a6181dc'
LAUNCH = '9fa70907e2c1494c8ca7bb4bec37cede58c5b4cf20d7e44d8251b2a4773c3e0b'

paths = _bind(paired.paths, SEEDS=SEEDS)
jobs = _bind(paired.jobs, paths=paths, job=job, EXE=EXE)
_overlay = _bind(paired.overlay, parents=parents, referee=referee, MODULES=MODULES,
                 EXE=EXE, SIM=SIM, BINARY=BINARY, registration=registration,
                 adapter=adapter, paths=paths, scripts=scripts)
_read_course = _bind(paired._read_course, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE, SIM=SIM,
                     registration=registration)


def overlay(folder, manifest, blobs):
    base, expected = _overlay(folder, manifest, blobs)
    with (folder/OTHER_PATH).open('xb') as f:
        f.write(registration.table('context'))
    expected[OTHER_PATH] = registration.OTHER
    return base, expected


def _read(root):
    result = _read_course(root)
    files = read_plan(root)[2]
    referee.verify(files)
    require(files[OTHER_PATH] == registration.OTHER, 'Changed second Runner table')
    return result


def _sealed(root):
    result, course, pins = _read(root)
    require(PLAN and LAUNCH and (result['plan'], result['launch']) == (PLAN, LAUNCH)
            and result['origins'] == adapter.PARENTS, 'Unsealed context package')
    return result, course, pins


def verify(root, dest, deals):
    plan, _, files = read_plan(root)
    members(root, plan, files, overlay=dest)
    require(control_reference(dest/FROZEN, 'controls.py') == REFERENCE, 'Changed evaluation rules')
    if deals:
        import context_registration as inputs
        # Swap only the disposable verification copy for the independent Bun expansion.
        original = regular(dest/TABLE).read_bytes()
        try:
            for arm, path in [('control', TABLE), ('context', OTHER_PATH)]:
                raw = regular(dest/path).read_bytes()
                rows = inputs.records(json.loads(raw), ROUNDS)
                result = inputs.expand(dest, raw, rows)
                table, registrations, *pins = registration.FIELDS[arm]
                require(result == dict(table=table, registrations=registrations,
                        workloads={label: [registration.WORKLOAD_BYTES, pin]
                                   for label, pin in zip(inputs.LABELS, pins, strict=True)}),
                        'Bun and Python schedule disagreement')
                for label, assigned in registration.ARMS.items():
                    if assigned == arm:
                        registration.expand(label, raw)
        finally:
            (dest/TABLE).write_bytes(original)


course = _bind(paired.course, _sealed=_sealed)
script_pins = _bind(paired.script_pins, _sealed=_sealed)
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
