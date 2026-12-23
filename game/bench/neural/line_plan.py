"""E1534. Compare line credit with the four original Voyage starts.

Run line_plan.py --preview --deals from the trusted operator's game/
directory. Publish with no arguments after review. Use --check to
audit the sealed package. No terminal Voyage weights enter this fork.
"""
import argparse
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular, require
import credit_live_plan as stage
import queue_line as worker
import relay_plan as source
from span_window import _bind
import voyage_plan as original
from voyage_plan import (BINARY, MID, MODULES, PAST, PAST_SHA, PREFIX, REFERENCE, REGISTRATIONS,
                         ROUNDS, SEEDS, TABLE, WORKLOADS, adapter, digest, fingerprint, members,
                         parents, paths, predecessor, read_plan, referee, registration, verify)


TARGET = Path('.neural/cloud-line-e1534')
WORKERS = (*original.WORKERS[:2], 'queue_line.py', 'line_gate.py', *original.WORKERS[2:])
PLAN = 'dd7c7d2a9a18c38fdc9ae50708055617ab9cb12541c554e3fa5e44d782a6cad1'
LAUNCH = '7fc963978649356e4642fec9996766599f5206cf28536b57ac0aadc0d134af16'
EXE, SIM, job = worker.EXE, worker.SIM, worker.job
CREDIT = ('line_credit.py', 'outlook_credit.py')
PINS = PREFIX+'circuit_pins.json'
jobs = _bind(source.jobs, job=job, SEEDS=SEEDS, EXE=EXE)


def check_registration():
    original.check_registration()
    require(EXE == '.neural/progress-e1534' and SIM == original.SIM
            and worker.SOURCES == CREDIT and worker.CROSSOVER.jobs == tuple(SEEDS)
            and jobs() == [dict(j, args=[*j['args'][:-1], EXE]) for j in original.jobs()],
            'Changed Voyage job, simulator or stream')


def scripts(manifest):
    prior = original.scripts(manifest)
    pins = worker.scripts(manifest)
    require(prior.items() <= pins.items() and pins.keys()-prior.keys() == set(CREDIT),
            'Expected only the two credit modules in addition to the Voyage learner')
    return pins


def template():
    signed, _, pins = original._sealed(original.TARGET)
    base, lanes, files = read_plan(original.TARGET)
    origins = regular(original.TARGET/'origins.json').read_bytes()
    require(fingerprint([base, lanes, files]) == original.PLAN
            and digest(origins) == signed['origins'] == adapter.PARENTS == parents.PARENTS
            and pins == original.scripts(origins) and files[original.EXE] == SIM,
            'Unexpected Voyage template or optimizer assignment')
    return base, files, origins, pins


def overlay(folder, manifest, inputs):
    base, files, prior = inputs
    changes = {}
    for name in CREDIT:
        raw = regular(HERE/name).read_bytes().replace(b'\r\n', b'\n')
        compile(raw, name, 'exec')
        changes[PREFIX+name] = raw
    pins = scripts(manifest)
    require(pins == prior | {name: digest(changes[PREFIX+name]) for name in CREDIT},
            'Changed credit source or worker pins')
    changes[PINS] = parents.canonical(pins)
    changes[EXE] = regular(BINARY.absolute()).read_bytes()
    require(files.keys() & changes.keys() == {PINS} and digest(changes[EXE]) == SIM,
            'Changed simulator or overlapping learner input')

    old = {original.EXE, PINS}
    members(original.TARGET, base, files, overlay=folder, replace=old)
    expected = {k: v for k, v in files.items() if k not in old}
    for name, data in changes.items():
        path = folder/name
        require(path.resolve().is_relative_to(folder.resolve()), 'Unsafe line input')
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as stream:
            stream.write(data)
        expected[name] = digest(data)
    referee.verify(expected)
    return base, expected


# Keep the same optimizer, fixed opponent, verifier and control checks.
_read_course = _bind(source._read_course, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE,
                     SIM=SIM, registration=registration, REFERENCE=REFERENCE)
_inspect = _bind(stage._read, _read_inputs=_bind(source._read, _read_course=_read_course), referee=referee)


def _read(root):
    result = _inspect(root)
    files = json.loads(regular(root/'files.json').read_bytes())
    require(result[0]['origins'] == adapter.PARENTS
            and {k for k in files if k.startswith('.neural/progress-e')} == {EXE},
            'Wrong starting optimizers or additional simulator')
    return result


def _sealed(root):
    result = _read(root)
    require(PLAN and LAUNCH and (result[0]['plan'], result[0]['launch']) == (PLAN, LAUNCH),
            'Unreviewed line package')
    return result


check_registration()
assemble = _bind(source.assemble, SEEDS=SEEDS, overlay=overlay, jobs=jobs, _read=_read)
course = _bind(stage.course, _sealed=_sealed)
script_pins = _bind(stage.script_pins, _sealed=_sealed)


def build(*, check=False, preview=False, deals=False):
    check_registration()
    require(source.operator_directory(HERE.parents[1], Path.cwd()) and TARGET.resolve() == TARGET.absolute()
            and not (preview and check), 'Unexpected location or operation')
    require(preview or (PLAN and LAUNCH), 'Review the line preview first')
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = TARGET if check else Path(tmp)/TARGET.name
        if not check:
            base, files, origins, pins = template()
            assemble(root, origins, (base, files, pins))
        result = (_read if preview else _sealed)(root)[0]
        verify(root, Path(tmp)/'verify', deals)
        if not preview and not check:
            root.rename(TARGET)
        return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    op = cli.add_mutually_exclusive_group()
    op.add_argument('--check', action='store_true')
    op.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
