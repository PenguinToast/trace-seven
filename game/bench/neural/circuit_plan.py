"""Seal the four E849 endpoints into a single E851 sustained continuation.

From game/, pass the signed E849 attempt for a new package. With --check
verify an existing package, optionally rechecking the original handoff too.
--deals checks the four complete Bun workloads one at a time.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular
import circuit_parents as parents
import circuit_registration as registration
from circuit_registration import REGISTRATIONS
import circuit_rule as adapter
import cloud_queue
import dual_queue
from dual_report import digest, require
import frontier_plan as source
from group_plan import check_live_graphs
from index_replicates import fingerprint
from ordered_curve_plan import PREFIX
from queue_circuit import EXE, MID, PAST, PAST_SHA, ROUNDS, SEEDS, SIM, WORKLOADS, job, scripts
from segment_plan import control_reference, members, read_plan, windows_json
from span_plan import schedule
from warm_plan import parent_file


TARGET = Path('.neural/cloud-circuit-e851')
BINARY = Path('.neural/linux-e850/trace7-sim')
WORKERS = (*source.WORKERS[:2], 'queue_circuit.py', 'circuit_gate.py', 'queue_span.py', 'span_window.py',
           'circuit_window.py', 'circuit_parents.py', 'circuit_registration.py', 'circuit_rule.py',
           *source.WORKERS[2:])
REFERENCE = source.REFERENCE
PLAN = '9d7193dcf2fc14a4d45f833f7a90f449f6d3607ca413f91800373201f627318c'
LAUNCH = 'e3255095745e6a41dcd809eb59c2c12a3a0c78550c72a1f8c7367190d0a6e3b0'
TABLE = '.neural/bounded-ab-source/bench/rust/range.json'


def jobs():
    return [job([PREFIX+'native_trial.py', '.neural/'+name, '--window-curve', str(ROUNDS),
                 '--scratch', parent_file(name), '--past', PAST, '--exe', EXE]) for name in SEEDS]


def paths():
    for name in SEEDS:
        yield name, 'lane0', parent_file(name)
        yield name, 'lane1', f'.neural/study/{name}/lane1.pt'


def overlay(folder, manifest, blobs):
    """Replace only the E849 starts, rotation, handoff and Rust binary."""
    base, lanes, files = read_plan(source.TARGET)
    require(fingerprint([base, lanes, files]) == source.PLAN == parents.PLAN
            and dual_queue.plan(source.TARGET)[1] == source.LAUNCH == parents.LAUNCH
            and files[source.EXE] == source.SIM and files[PAST] == PAST_SHA
            and files[TABLE] == source.frontier_registration.TABLE
            and all(files[PREFIX+k] == v for k, v in source.SCRIPTS.items()), 'Changed E849 source')
    old = {source.EXE, TABLE, PREFIX+'warm_rate.py', *(parent_file(k) for k in source.SEEDS)}
    members(source.TARGET, base, files, overlay=folder, replace=old)
    expected = {k: v for k, v in files.items() if k not in old}
    pins = scripts(manifest)
    starts = parents.decode(manifest, digest(manifest))
    changes = {EXE: regular(BINARY).read_bytes(), TABLE: registration.table(),
               PREFIX+'warm_rate.py': adapter.binding(manifest),
               PREFIX+'circuit_pins.json': parents.canonical(pins)}
    for module in (adapter, registration, parents):
        p = Path(module.__file__)
        changes[PREFIX+p.name] = regular(p).read_bytes().replace(b'\r\n', b'\n')
    for name, lane, path in paths():
        parents.admit(starts[name][lane], name, lane, blobs[name][lane])
        changes[path] = blobs[name][lane]
    require(digest(changes[EXE]) == SIM and expected.keys().isdisjoint(changes), 'Changed circuit inputs')
    for name, data in changes.items():
        if name.endswith('.py'):
            compile(data, name, 'exec')
        p = folder/name
        p.parent.mkdir(parents=True, exist_ok=True)
        with p.open('xb') as out:
            out.write(data)
        expected[name] = digest(data)
    return base, expected


def _read(root):
    plan, lanes, files = read_plan(root)
    _, launch, payload = dual_queue.plan(root)
    require(root.name == TARGET.name and plan['jobs'] == jobs() and lanes == [[k] for k in SEEDS]
            and (ROUNDS, MID) == (240, 120) and tuple(p.name for p in payload[2:]) == WORKERS
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed sustained training plan')
    # This local copy is a convenience for readback. The launch binds it
    # through the exact bytes of warm_rate.py in the signed input archive.
    path = regular(root/'origins.json')
    require(path.stat().st_size <= 65536, 'Oversized origins')
    manifest = path.read_bytes()
    course = adapter.Course(manifest, digest(manifest))
    pins = scripts(manifest)
    weights = {k: v for k, v in files.items() if k.endswith('.pt')}
    require(weights == {PAST: PAST_SHA, **{path: course.parents[k][lane]['checkpoint']
                                        for k, lane, path in paths()}}
            and all(files[PREFIX+k] == v for k, v in pins.items())
            and files[PREFIX+'circuit_pins.json'] == digest(parents.canonical(pins))
            and files[EXE] == SIM and files[TABLE] == registration.TABLE, 'Changed circuit handoff')
    check_live_graphs(files)
    result = dict(plan=fingerprint([plan, lanes, files]), launch=launch, inputs=plan['inputs'],
                  origins=digest(manifest), reference=REFERENCE, files=len(files),
                  bytes=(root/'inputs.tar.gz').stat().st_size)
    return result, course, pins


def _sealed(root):
    result, course, pins = _read(root)
    require((result['plan'], result['launch']) == (PLAN, LAUNCH), 'Unexpected E851 pins '+str(result))
    return result, course, pins


def course(root):
    return _sealed(root)[1]


def script_pins(root):
    return _sealed(root)[2]


def verify(root, dest, deals):
    plan, _, files = read_plan(root)
    members(root, plan, files, overlay=dest)
    frozen = dest/'.neural/bounded-ab-source'
    require(control_reference(frozen, 'controls.py') == REFERENCE, 'Changed offline evaluation rules')
    if deals:
        require(registration.fingerprint() == REGISTRATIONS, 'Changed expanded registrations')
        for label in WORKLOADS:
            raw = subprocess.check_output(['bun', frozen/'bench/rust/policy_probe.ts', '--seed', label,
                                           '--rounds', str(ROUNDS), '--shards', '1', '--shard', '0'])
            require(len(raw) == registration.WORKLOAD_BYTES, 'Unexpected workload size')
            schedule(label, raw, sys.modules[__name__])
            del raw


def assemble(root, manifest, blobs):
    """Build inside a disposable folder. Only build() can publish a verified package."""
    folder = root/'overlay'
    base, files = overlay(folder, manifest, blobs)
    cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in jobs()], files, folder/'bun')
    (root/'lanes.json').write_bytes(windows_json([[k] for k in SEEDS]))
    (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
    (root/'origins.json').write_bytes(manifest)
    plan, _, saved = read_plan(root)
    require(plan == dict(base, jobs=jobs(), inputs=plan['inputs']) and saved == files, 'Changed E851 overlay')
    folder.rename(root.parent/'assembled')
    return _read(root)[0]


def build(attempt=None, check=False, deals=False):
    require(Path.cwd() == HERE.parents[1] and TARGET.resolve() == TARGET.absolute(),
            'Run in game/ with a direct .neural workspace')
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = TARGET if check else Path(tmp)/TARGET.name
        if check:
            if attempt is not None:
                raw, _ = parents.seal(attempt)
                require(regular(root/'origins.json').read_bytes() == raw, 'Changed E849 source report')
        else:
            require(attempt is not None, 'Expected E849 terminal attempt')
            assemble(root, *parents.seal(attempt))
        result = _sealed(root)[0]
        verify(root, Path(tmp)/'verify', deals)
        if not check:
            root.rename(TARGET)
        return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    cli.add_argument('--check', action='store_true')
    cli.add_argument('--deals', action='store_true')
    args = cli.parse_args()
    print(json.dumps(build(args.attempt, args.check, args.deals)))
