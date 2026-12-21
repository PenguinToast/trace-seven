"""E991. Check E966 staging under the same direct referee on all four E900 continuations.

Use --preview --deals with the completed E900 attempt. The simulator
and learner overlays come from the signed E859 template, the four
optimizers and signed history from E900. No E907 or E983 weights.
"""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular
import cloud_queue
from index_replicates import fingerprint
from queue_credit_stage import MODULES, EXE, SIM, SEEDS, WORKLOADS, ROUNDS, MID, PAST, PAST_SHA, job, scripts
import relay_plan as source
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import credit_parents as parents
import credit_referee as referee
import credit_live_registration as registration
from credit_live_registration import REGISTRATIONS
import credit_rule as adapter
import credit_gate
import stride_plan as parent_plan


TARGET = Path('.neural/cloud-credit-e991')
BINARY = Path('.neural/linux-e979/trace7-sim')
STAGE_BINARY = Path('.neural/credit-linux-e964/linux-a/libcredit_stream.so')
WORKERS = (*source.WORKERS[:2], *cloud_queue.CREDIT_STAGE_WORKERS, *source.WORKERS[2:])
PLAN = 'e79d3b094b958846a373a42d57622dbc88317f4241f516870df8406ffbdb5c46'
LAUNCH = 'c084e494cc3b5da4565a67b08cdc9833cee6298fb9279d6509a48248dd460e7e'

jobs = _bind(source.jobs, job=job, SEEDS=SEEDS, EXE=EXE)
paths = _bind(source.paths, SEEDS=SEEDS)


def overlay(folder, manifest, blobs):
    signed, _, _ = source._sealed(source.TARGET)
    base, lanes, files = read_plan(source.TARGET)
    previous, course, prior_pins = parent_plan._sealed(parent_plan.TARGET)
    require(fingerprint([base, lanes, files]) == signed['plan'] and files[source.EXE] == source.SIM
            and previous['plan'] == parents.PLAN and previous['launch'] == parents.LAUNCH
            and previous['inputs'] == parents.INPUTS and previous['origins'] == parents.MANIFEST
            and prior_pins['native.py'] == parents.WORKER, 'Unexpected template or training predecessor')
    starts = parents.decode(manifest, digest(manifest))
    old_weights = {path for _, _, path in source.paths()}
    require({k for k in files if k.endswith('.pt')} == old_weights | {PAST},
            'Unexpected weight in E859 archive')
    binary = regular(BINARY).read_bytes()
    library = regular(STAGE_BINARY).read_bytes()
    require(digest(binary) == SIM and digest(library) == credit_gate.PIN, 'Unexpected actor or staging library')
    changes = {EXE: binary, credit_gate.LIBRARY.as_posix(): library}
    for name, lane, path in paths():
        endpoint = starts[name][lane]
        origin = parents.lineage(course, name, lane)
        require(origin.items() <= endpoint.items(), 'Changed E900 starting assignment')
        parents.admit(endpoint, name, lane, blobs[name][lane])
        changes[path] = blobs[name][lane]
    pins = scripts(manifest)
    changes[TABLE] = registration.table()
    changes[PREFIX+'warm_rate.py'] = adapter.binding(manifest)
    changes[PREFIX+'circuit_pins.json'] = parents.canonical(pins)
    for path in [*(Path(m.__file__) for m in MODULES), HERE/'credit_stage.py']:
        changes[PREFIX+path.name] = regular(path).read_bytes().replace(b'\r\n', b'\n')
    old = old_weights | {source.EXE, TABLE, PREFIX+'warm_rate.py', PREFIX+'circuit_pins.json'}
    members(source.TARGET, base, files, overlay=folder, replace=old)
    expected = referee.stage(folder, {k: v for k, v in files.items() if k not in old})
    require(expected.keys().isdisjoint(changes), 'Duplicate staging input')
    for name, data in changes.items():
        if name.endswith('.py'):
            compile(data, name, 'exec')
        path = folder/name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as stream:
            stream.write(data)
        expected[name] = digest(data)
    require(all(expected[PREFIX+k] == v for k, v in pins.items()), 'Changed staging worker')
    referee.verify(expected)
    return base, expected


# Retain the complete archive, worker, completion library and evidence checks.
_read_course = _bind(source._read_course, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE, SIM=SIM,
                     registration=registration, REFERENCE=REFERENCE)
_read_inputs = _bind(source._read, _read_course=_read_course)


def _read(root):
    result = _read_inputs(root)
    files = json.loads((root/'files.json').read_bytes())
    referee.verify(files)
    require(files[credit_gate.LIBRARY.as_posix()] == credit_gate.PIN, 'Changed staging library')
    return result


assemble = _bind(source.assemble, SEEDS=SEEDS, overlay=overlay, jobs=jobs, _read=_read)
_verify = _bind(source.verify, REFERENCE=REFERENCE, registration=registration, REGISTRATIONS=REGISTRATIONS,
                WORKLOADS=WORKLOADS, __name__=__name__)


def verify(root, dest, deals):
    referee.verify(json.loads((root/'files.json').read_bytes()))
    _verify(root, dest, deals)


def _sealed(root):
    result, course, pins = _read(root)
    require((result['plan'], result['launch']) == (PLAN, LAUNCH) and result['origins'] == adapter.PARENTS,
            'Unverified E991 staging package or E900 parents')
    return result, course, pins


def course(root):
    return _sealed(root)[1]


def script_pins(root):
    return _sealed(root)[2]


_build = _bind(source.build, TARGET=TARGET, parents=parents, assemble=assemble, _read=_read,
               _sealed=_sealed, verify=verify)


def build(attempt=None, check=False, deals=False, *, preview=False):
    require(check or attempt is not None, 'Expected both final E900 archives')
    return _build(attempt, check, deals, preview=preview)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
