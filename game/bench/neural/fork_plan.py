"""Assemble two independent two-round training waves from the sealed E1343 inputs.

Run on the trusted operator from game/. This does not access the rental.
Use --preview before pinning, and --check to audit an existing package.
"""
import argparse
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import credit_live_plan as stage
import fork_assignment
import fork_overlay
import queue_fork
import relay_plan as source
from span_window import _bind
import sustained_operator
import traverse_plan as original
import traverse_window


GROUPS = ('forkfirst', 'forksecond')
TARGETS = tuple(Path(f'.neural/cloud-{name}-e1367') for name in GROUPS)
ROOTS = tuple(t.name for t in TARGETS)
PINS = (
    ('d6bb1812cf320227d95acdde177533f5d9051f13efe9864bb0091dde20d707ff',
     '1cee6d262677b5de2c049973aaf01f2c9c6def44309f99497da30f3b9228a8d6'),
    ('befe3e57f351ca26c255a6f22c094a24480d73f6720da07ca9ccb2ee4ffd7be1',
     '95b374609ce7277e24cf9e33beb3af58182d094f783ace5cb7b8d362c479a639'),
)
HERE = Path(__file__).resolve().parent


def template():
    result, _, pins = original._sealed(original.TARGET)
    base, lanes, files = original.read_plan(original.TARGET)
    origins = regular((original.TARGET/'origins.json').absolute()).read_bytes()
    require(result['launch'] == fork_assignment.LAUNCH and result['origins'] == fork_assignment.PARENTS
            and original.fingerprint([base, lanes, files]) == original.PLAN
            and original.digest(origins) == result['origins'] and files[original.EXE] == original.SIM,
            'Changed Traverse template')
    return base, files, origins, pins


def _overlay(folder, manifest, assignments, *, wave, worker):
    base, files, origins, pins = template()
    require(manifest == origins, 'Unexpected optimizer starts')
    changes = fork_overlay.changes(wave, assignments, origins, pins)
    changes[worker.EXE] = regular(original.BINARY.absolute()).read_bytes()
    old = {original.EXE, original.PREFIX+'circuit_pins.json', original.PREFIX+'native.py'}
    require(files.keys() & changes.keys() == old-{original.EXE}
            and original.digest(changes[worker.EXE]) == original.SIM, 'Unexpected replaced input')
    original.members(original.TARGET, base, files, overlay=folder, replace=old)
    expected = {k: v for k, v in files.items() if k not in old}
    for name, data in changes.items():
        path = folder/name
        require(path.resolve().is_relative_to(folder), 'Unsafe planning input')
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as out:
            out.write(data)
        expected[name] = original.digest(data)
    original.referee.verify(expected)
    return base, expected


def course(wave):
    worker = queue_fork.build(wave)
    plan, launch = PINS[wave]
    target = TARGETS[wave]
    jobs = _bind(source.jobs, job=worker.job, SEEDS=original.SEEDS, EXE=worker.EXE)
    workers = (*original.WORKERS[:2], 'queue_fork.py', 'fork_receipt.py', *original.WORKERS[2:])

    def scripts(origins):
        return worker._fixed() | {'warm_rate.py': original.digest(original.adapter.binding(origins))}

    ordinary = _bind(source._read_course, TARGET=target, jobs=jobs, SEEDS=original.SEEDS, WORKERS=workers,
                     adapter=original.adapter, scripts=scripts, paths=original.paths, parents=original.parents,
                     EXE=worker.EXE, SIM=worker.SIM, registration=original.registration, REFERENCE=original.REFERENCE)
    inspect = _bind(stage._read, _read_inputs=_bind(source._read, _read_course=ordinary), referee=original.referee)

    def read(root):
        result, adapter, pins = inspect(root)
        files = json.loads(regular(root/'files.json').read_bytes())
        require(result['origins'] == fork_assignment.PARENTS and original.EXE not in files
                and queue_fork.SUPPLEMENT.items() <= files.items()
                and {n for n in files if n.startswith('.neural/progress-e')} == {worker.EXE, fork_overlay.EXE},
                'Unexpected primary or alternative simulator')
        return result, adapter, pins

    def sealed(root):
        result = read(root)
        require((result[0]['plan'], result[0]['launch']) == (plan, launch), 'Unreviewed planning wave')
        return result

    def overlay(folder, manifest, assignments):
        return _overlay(folder, manifest, assignments, wave=wave, worker=worker)

    assemble = _bind(source.assemble, SEEDS=original.SEEDS, overlay=overlay, jobs=jobs, _read=read)
    shared = {k: getattr(original, k) for k in (
        'adapter', 'SEEDS', 'ROUNDS', 'MID', 'PREFIX', 'REFERENCE', 'WORKLOADS', 'SIM', 'PAST', 'PAST_SHA',
        'paths', 'parents', 'registration', 'verify', 'read_plan', 'fingerprint')}
    return SimpleNamespace(**shared, worker=worker, TARGET=target, PLAN=plan, LAUNCH=launch,
                           EXE=worker.EXE, WORKERS=workers, jobs=jobs, assemble=assemble, read=read,
                           _sealed=sealed, course=_bind(stage.course, _sealed=sealed),
                           script_pins=_bind(stage.script_pins, _sealed=sealed))


def readers(wave):
    app = course(wave)
    reader = sustained_operator.readers(app, traverse_window, app.TARGET.name, dict(original.SEEDS))
    reader.plan, reader.worker = app, app.worker
    return reader


def build(wave, *, check=False, preview=False, deals=False):
    app = course(wave)
    target = app.TARGET
    require(source.operator_directory(HERE.parents[1], Path.cwd()) and target.resolve() == target.absolute()
            and not (preview and check), 'Unexpected location or operation')
    if not check and os.path.lexists(target):
        raise FileExistsError(target)
    with TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        root = target if check else Path(tmp)/target.name
        if not check:
            _, _, origins, _ = template()
            app.assemble(root, origins, fork_assignment.checked())
        result = (app.read if preview else app._sealed)(root)[0]
        app.verify(root, Path(tmp)/'verify', deals)
        if not preview and not check:
            root.rename(target)
        return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('wave', type=int, choices=(0, 1))
    op = cli.add_mutually_exclusive_group()
    op.add_argument('--check', action='store_true')
    op.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
