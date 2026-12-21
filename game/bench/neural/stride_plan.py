"""E900. Package Stride from the signed E859 inputs and both audited endpoints.

Use --preview with a completed E859 attempt to obtain candidate pins without
publishing. Publication and --check require the two reviewed Stride pins.
--deals independently checks all four complete workloads with the frozen Bun probe.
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
from queue_stride import EXE, SIM, SEEDS, WORKLOADS, ROUNDS, MID, PAST, PAST_SHA, job, scripts
import relay_plan as source
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import stride_parents as parents
import stride_referee as referee
import stride_registration as registration
from stride_registration import REGISTRATIONS
import stride_rule as adapter


TARGET = Path('.neural/cloud-stride-e900')
WORKERS = (*source.WORKERS[:2], *cloud_queue.STRIDE_WORKERS, *source.WORKERS[2:])
PLAN = '00daeb954c92140b34bf20cb6fef91ee44d359155cd06dab1b9c70034f6bf79f'
LAUNCH = '97c4fba113d5d1f2233b1f1d485dec53829c234925c626e9509e49863671eeca'

jobs = _bind(source.jobs, job=job, SEEDS=SEEDS, EXE=EXE)
paths = _bind(source.paths, SEEDS=SEEDS)


def overlay(folder, manifest, blobs):
    """Keep E859's simulator and evaluation tree. Stage E901 only in this new overlay."""
    signed, course, prior_pins = source._sealed(source.TARGET)
    base, lanes, files = read_plan(source.TARGET)
    require(fingerprint([base, lanes, files]) == signed['plan'] == parents.PLAN
            and signed['launch'] == parents.LAUNCH and base['inputs'] == parents.INPUTS
            and signed['origins'] == parents.MANIFEST and prior_pins['native.py'] == parents.WORKER
            and files[EXE] == SIM and registration.START == source.registration.START + source.ROUNDS,
            'Unexpected E859 training predecessor')
    starts = parents.decode(manifest, digest(manifest))
    old_weights = {path for _, _, path in source.paths()}
    require({k for k in files if k.endswith('.pt')} == old_weights | {PAST},
            'Unexpected weight in E859 archive')
    changes = {}
    for name, lane, path in paths():
        endpoint = starts[name][lane]
        origin = parents.lineage(course, name, lane)
        require(origin.items() <= endpoint.items(), 'Changed E859 starting assignment')
        parents.admit(endpoint, name, lane, blobs[name][lane])
        changes[path] = blobs[name][lane]
    pins = scripts(manifest)
    changes[TABLE] = registration.table()
    changes[PREFIX+'warm_rate.py'] = adapter.binding(manifest)
    changes[PREFIX+'circuit_pins.json'] = parents.canonical(pins)
    for module in (adapter, registration, parents):
        path = Path(module.__file__)
        changes[PREFIX+path.name] = regular(path).read_bytes().replace(b'\r\n', b'\n')
    old = old_weights | {TABLE, PREFIX+'warm_rate.py', PREFIX+'circuit_pins.json'}
    members(source.TARGET, base, files, overlay=folder, replace=old)
    expected = referee.stage(folder, {k: v for k, v in files.items() if k not in old})
    require(expected.keys().isdisjoint(changes), 'Duplicate stride input')
    for name, data in changes.items():
        if name.endswith('.py'):
            compile(data, name, 'exec')
        path = folder/name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as stream:
            stream.write(data)
        expected[name] = digest(data)
    require(all(expected[PREFIX+k] == v for k, v in pins.items()), 'Changed Stride worker')
    referee.verify(expected)
    return base, expected


# Retain the complete archive, worker, completion library and evidence checks.
_read_course = _bind(source._read_course, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE, SIM=SIM,
                     registration=registration, REFERENCE=REFERENCE)
_read_inputs = _bind(source._read, _read_course=_read_course)


def _read(root):
    result = _read_inputs(root)
    referee.verify(json.loads((root/'files.json').read_bytes()))
    return result


assemble = _bind(source.assemble, SEEDS=SEEDS, overlay=overlay, jobs=jobs, _read=_read)
_verify = _bind(source.verify, REFERENCE=REFERENCE, registration=registration, REGISTRATIONS=REGISTRATIONS,
                WORKLOADS=WORKLOADS, __name__=__name__)


def verify(root, dest, deals):
    referee.verify(json.loads((root/'files.json').read_bytes()))
    _verify(root, dest, deals)


def _sealed(root):
    result, course, pins = _read(root)
    require((result['plan'], result['launch']) == (PLAN, LAUNCH), 'Unverified stride package')
    return result, course, pins


def course(root):
    return _sealed(root)[1]


def script_pins(root):
    return _sealed(root)[2]


_build = _bind(source.build, TARGET=TARGET, parents=parents, assemble=assemble, _read=_read,
               _sealed=_sealed, verify=verify)


def build(attempt=None, check=False, deals=False, *, preview=False):
    require(check or attempt is not None, 'Expected both final E859 archives')
    return _build(attempt, check, deals, preview=preview)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
