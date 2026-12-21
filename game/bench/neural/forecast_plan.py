"""E907. Isolated, matched forecast pilot after the authenticated E900 course.

Use --preview --deals on the terminal Stride attempt before pinning this
pilot. Checkpoint identities come from the verified terminal archives.
Fixtures and unsealed inputs cannot authorize a launch.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular
import cloud_queue
import dual_queue
import forecast_parents as parents
import forecast_registration as registration
from forecast_registration import REGISTRATIONS
import forecast_rule as adapter
import future_overlay
from group_plan import check_live_graphs
from index_replicates import fingerprint
from queue_forecast import (EXE, SIM, PAST, PAST_SHA, OVERLAY, SEEDS, LANES, TREATMENT, WORKLOADS,
                            ROUNDS, MID, job, scripts)
import relay_plan as source
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from segment_plan import control_reference, windows_json
from span_plan import schedule
from span_window import _bind
from warm_plan import parent_file


TARGET = Path('.neural/cloud-forecast-e907')
BINARY = Path('.neural/actor-e905/trace7-sim')
WORKERS = (*source.WORKERS[:2], *cloud_queue.FORECAST_WORKERS, *source.WORKERS[2:])
PLAN = 'fdaeb029937dfb148e12aade077bf50d11f3d1dbdb11a075e1201a67561046a5'
LAUNCH = '47f972af47c07e001b6dd36c48073d6e68b4b5cda183437c77ffcc7f7da21352'


def paths():
    for name in SEEDS:
        yield name, parent_file(name)


def jobs():
    return [job([PREFIX+'native_trial.py', '.neural/'+name, '--window-curve', str(ROUNDS),
                 '--scratch', path, '--past', PAST, '--exe', EXE]) for name, path in paths()]


def overlay(folder, manifest, blobs):
    # Retain the E859 policy, original independent referee, controls and CPU
    # evaluators. Stride's private verifier crossover is a different study.
    signed, _, _ = source._sealed(source.TARGET)
    base, lanes, files = read_plan(source.TARGET)
    require(fingerprint([base, lanes, files]) == signed['plan'] and files[source.EXE] == source.SIM
            and files[PAST] == PAST_SHA and set(OVERLAY) == future_overlay.ORIGINAL.keys()
            and all(files[PREFIX+k] == v for k, v in future_overlay.ORIGINAL.items()),
            'Unexpected frozen learner')
    starts = parents.decode(manifest, digest(manifest))
    old = {path for _, _, path in source.paths()}
    require({k for k in files if k.endswith('.pt')} == old | {PAST} and blobs.keys() == starts.keys(),
            'Unexpected weight')
    old.update((TABLE, source.EXE, PREFIX+'warm_rate.py', PREFIX+'circuit_pins.json'))
    members(source.TARGET, base, files, overlay=folder, replace=old)
    expected = {k: v for k, v in files.items() if k not in old}
    pins = scripts(manifest)
    changes = {EXE: regular(BINARY).read_bytes(), TABLE: registration.table(),
               PREFIX+'warm_rate.py': adapter.binding(manifest),
               PREFIX+'circuit_pins.json': parents.canonical(pins)}
    require(digest(changes[EXE]) == SIM, 'Changed Linux actor')
    for name, path in paths():
        parents.admit(starts[name], name, blobs[name])
        changes[path] = blobs[name]
    for name in ('future_menu', 'future_objective', 'forecast_registration', 'forecast_parents', 'forecast_rule'):
        file = name+'.py'
        changes[PREFIX+file] = regular(HERE/file).read_bytes().replace(b'\r\n', b'\n')
    require(expected.keys().isdisjoint(changes), 'Duplicate forecast input')
    for name, pin in OVERLAY.items():
        key = PREFIX+name
        path = regular(folder/key)
        data = future_overlay.render(name, path.read_bytes())
        require(digest(data) == pin, 'Wrong forecast patch')
        path.write_bytes(data)
        expected[key] = pin
    for name, data in changes.items():
        if name.endswith('.py'):
            compile(data, name, 'exec')
        path = folder/name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as stream:
            stream.write(data)
        expected[name] = digest(data)
    require(all(expected[PREFIX+k] == v for k, v in pins.items()), 'Changed forecast learner')
    return base, expected


def _read(root):
    plan, lanes, files = read_plan(root)
    _, launch, payload = dual_queue.plan(root)
    require(root.name == TARGET.name and plan['jobs'] == jobs() and lanes == [[k] for k in SEEDS]
            and (ROUNDS, MID) == (40, 16) and tuple(p.name for p in payload[2:]) == WORKERS
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed forecast plan')
    path = regular(root/'origins.json')
    require(path.stat().st_size <= 65536, 'Oversized origins')
    manifest = path.read_bytes()
    course = adapter.Course(manifest, digest(manifest))
    pins = scripts(manifest)
    weights = {k: v for k, v in files.items() if k.endswith('.pt')}
    require(weights == {PAST: PAST_SHA, **{p: course.parents[k]['checkpoint'] for k, p in paths()}}
            and all(files[PREFIX+k] == v for k, v in pins.items())
            and files[PREFIX+'circuit_pins.json'] == digest(parents.canonical(pins))
            and all(files[source.FROZEN+k] == v for k, v in source.SOURCES.items())
            and files[EXE] == SIM and source.EXE not in files and files[TABLE] == registration.TABLE,
            'Changed forecast handoff')
    check_live_graphs(files)
    result = dict(plan=fingerprint([plan, lanes, files]), launch=launch, inputs=plan['inputs'],
                  origins=digest(manifest), reference=REFERENCE, files=len(files),
                  bytes=(root/'inputs.tar.gz').stat().st_size)
    return result, course, pins


def _sealed(root):
    import stride_plan
    result, course, pins = _read(root)
    doc = json.loads((root/'origins.json').read_bytes())
    require(PLAN and LAUNCH and (result['plan'], result['launch']) == (PLAN, LAUNCH)
            and (doc['plan'], doc['launch']) == (stride_plan.PLAN, stride_plan.LAUNCH),
            'Unsealed forecast package')
    return result, course, pins


def course(root):
    return _sealed(root)[1]


def script_pins(root):
    return _sealed(root)[2]


def verify(root, dest, deals):
    plan, _, files = read_plan(root)
    members(root, plan, files, overlay=dest)
    frozen = dest/source.FROZEN
    require(control_reference(frozen, 'controls.py') == REFERENCE, 'Changed evaluation rules')
    if deals:
        for name in SEEDS:
            label = name+'-0'
            raw = subprocess.check_output(['bun', frozen/'bench/rust/policy_probe.ts', '--seed', label,
                                           '--rounds', str(ROUNDS), '--shards', '1', '--shard', '0'])
            require(len(raw) == registration.WORKLOAD_BYTES and digest(raw) == WORKLOADS[name+'-1'],
                    'Unmatched chance streams')
            schedule(label, raw, sys.modules[__name__])


assemble = _bind(source.assemble, SEEDS=SEEDS, overlay=overlay, jobs=jobs, _read=_read)
_build = _bind(source.build, TARGET=TARGET, parents=parents, assemble=assemble, _read=_read,
               _sealed=_sealed, verify=verify)


def build(attempt=None, check=False, deals=False, *, preview=False):
    require(check or attempt is not None, 'Expected both E900 terminal archives')
    return _build(attempt, check, deals, preview=preview)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
