"""E983. Matched LR fork from the E900 base endpoints.

Use --preview --deals with the Stride attempt, pin reviewed digests and
repeat without --preview. The independent E907 run is a scheduling
predecessor only. Its weights, labels and head have no path to this worker.
"""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular
import cloud_queue
import forecast_plan as matched
from index_replicates import fingerprint
from queue_tempo import (EXE, SIM, PAST, PAST_SHA, MODULES, SEEDS, LANES, TREATMENT,
                         WORKLOADS, ROUNDS, MID, job, scripts)
import relay_plan as source
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import tempo_parents as parents
import tempo_referee as referee
import tempo_registration as registration
from tempo_registration import REGISTRATIONS
import tempo_rule as adapter


TARGET = Path('.neural/cloud-tempo-e983')
BINARY = Path('.neural/linux-e979/trace7-sim')
WORKERS = (*source.WORKERS[:2], *cloud_queue.TEMPO_WORKERS, *source.WORKERS[2:])
PLAN = 'eccc9fd682384a54a043d99802182a83f1aa56c1b9ca04c086718e05cdadac60'
LAUNCH = '623c7cd81342b6c28206d1e9908454908813f9a7c9bc02d2015532f2b6921c0e'

paths = _bind(matched.paths, SEEDS=SEEDS)


def jobs():
    return [job([PREFIX+'native_trial.py', '.neural/'+name, '--window-curve', str(ROUNDS),
                 '--scratch', path, '--past', PAST, '--exe', EXE]) for name, path in paths()]


def overlay(folder, manifest, blobs):
    signed, _, _ = source._sealed(source.TARGET)
    base, lanes, files = read_plan(source.TARGET)
    require(fingerprint([base, lanes, files]) == signed['plan'] and files[source.EXE] == source.SIM
            and files[PAST] == PAST_SHA, 'Unexpected frozen learner')
    starts = parents.decode(manifest, digest(manifest))
    old = {path for _, _, path in source.paths()}
    require({k for k in files if k.endswith('.pt')} == old | {PAST} and blobs.keys() == starts.keys(),
            'Unexpected weight')
    old.update((TABLE, source.EXE, PREFIX+'warm_rate.py', PREFIX+'circuit_pins.json'))
    members(source.TARGET, base, files, overlay=folder, replace=old)
    expected = referee.stage(folder, {k: v for k, v in files.items() if k not in old})
    pins = scripts(manifest)
    changes = {EXE: regular(BINARY).read_bytes(), TABLE: registration.table(),
               PREFIX+'warm_rate.py': adapter.binding(manifest),
               PREFIX+'circuit_pins.json': parents.canonical(pins)}
    require(digest(changes[EXE]) == SIM, 'Changed Linux actor')
    for name, path in paths():
        parents.admit(starts[name], name, blobs[name])
        changes[path] = blobs[name]
    for module in MODULES:
        file = regular(Path(module.__file__))
        changes[PREFIX+file.name] = file.read_bytes().replace(b'\r\n', b'\n')
    require(expected.keys().isdisjoint(changes), 'Duplicate pilot input')
    for name, data in changes.items():
        if name.endswith('.py'):
            compile(data, name, 'exec')
        path = folder/name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as stream:
            stream.write(data)
        expected[name] = digest(data)
    require(all(expected[PREFIX+k] == v for k, v in pins.items()), 'Changed rate pilot learner')
    return base, expected


_read_course = _bind(matched._read, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE, SIM=SIM,
                     registration=registration, ROUNDS=ROUNDS, MID=MID)


def _read(root):
    result = _read_course(root)
    referee.verify(read_plan(root)[2])
    return result


def _sealed(root):
    import stride_plan
    result, course, pins = _read(root)
    doc = json.loads((root/'origins.json').read_bytes())
    require(PLAN and LAUNCH and (result['plan'], result['launch']) == (PLAN, LAUNCH)
            and result['origins'] == adapter.PARENTS
            and (doc['plan'], doc['launch']) == (stride_plan.PLAN, stride_plan.LAUNCH),
            'Unsealed rate package')
    return result, course, pins


course = _bind(matched.course, _sealed=_sealed)
script_pins = _bind(matched.script_pins, _sealed=_sealed)
verify = _bind(matched.verify, SEEDS=SEEDS, ROUNDS=ROUNDS, WORKLOADS=WORKLOADS,
               registration=registration, __name__=__name__)
assemble = _bind(source.assemble, SEEDS=SEEDS, overlay=overlay, jobs=jobs, _read=_read)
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
