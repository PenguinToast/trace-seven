"""E449. Build or --check the ordered curve with authenticated sparse recovery.

Run from game/ with python -B bench/neural/window_plan.py [--check].
Only the E448 simulator changes inside the E428 input tar. The recovery
modules are pinned separately in the dual launch payload.
"""
import argparse
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
import ordered_curve_plan as prior
from queue_window_curve import EXE, ROUNDS, SCRIPTS, SEEDS, SIM, WORKLOADS, job
from segment_plan import control_reference, members, read_plan, windows_json

SOURCE = prior.TARGET
TARGET = Path('.neural/cloud-window-e449')
BINARY = Path('.neural/linux-e448b/trace7-sim')
REFERENCE = prior.REFERENCE
REGISTRATIONS = prior.REGISTRATIONS
WORKERS = (*prior.WORKERS[:2], 'queue_window_curve.py', 'window_worker.py',
           'checkpoint_window.py', 'window_archive.py', *prior.WORKERS[2:])
PLAN = '1f664306ac2639f5055c553dc3e2208e1f34b244b2cb07baaff05283bbfe792d'
LAUNCH = 'dacd5e08658e86abb05aad761d33d09e02d2be1faf45661ccd53322880426af2'


def jobs(source):
    result = []
    for old, name in zip(source, SEEDS, strict=True):
        args = old['args']
        require(args[0] == prior.PREFIX+'native_trial.py' and args[2:4] == ['--ordered-curve', '40']
                and args[-1] == prior.EXE, 'Changed E428 arguments')
        result.append(job([args[0], '.neural/'+name, '--window-curve', *args[3:-1], EXE]))
    return result


def expected(files):
    require(files[prior.EXE] == prior.SIM and EXE not in files
            and all(files[prior.PREFIX+k] == sha for k, sha in SCRIPTS.items()), 'Changed E428 worker')
    result = files.copy()
    del result[prior.EXE]
    result[EXE] = SIM
    return result


def assemble(root, base, files):
    overlay = root/'overlay'
    members(SOURCE, base, files, overlay=overlay, replace={prior.EXE})
    require(BINARY.resolve(strict=True) == BINARY.absolute(), 'Expected a local simulator')
    binary = BINARY.read_bytes()
    require(binary.startswith(b'\x7fELF') and digest(binary) == SIM, 'Changed E448 simulator')
    with (overlay/EXE).open('xb') as out:
        out.write(binary)
    queue = [dict(j, inputs=[j['args'][0]]) for j in jobs(base['jobs'])]
    cloud_queue.build(root, queue, list(expected(files)), overlay/'bun')
    (root/'lanes.json').write_bytes(windows_json([[k] for k in SEEDS]))
    (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))


def verify(root, base, files, extracted):
    plan, groups, actual = read_plan(root)
    require(plan == dict(base, inputs=plan['inputs'], jobs=jobs(base['jobs']))
            and groups == [[k] for k in SEEDS] and actual == expected(files)
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(actual, sort_keys=True).encode(),
            'Changed window inputs or assignment')
    members(root, plan, actual, overlay=extracted)
    reference = control_reference(extracted/'.neural/bounded-ab-source', 'controls.py')
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == WORKERS and ROUNDS == 40
            and set(WORKLOADS) == {f'{k}-{i}' for k in SEEDS for i in (0, 1)}
            and len({s for pair in SEEDS.values() for s in pair}) == len(set(WORKLOADS.values())) == 4,
            'Changed harness or duplicate streams')
    pins = dict(plan=fingerprint([plan, groups, actual]), launch=launch, inputs=plan['inputs'],
                files=len(actual), simulator=SIM, reference=reference)
    require((pins['plan'], launch, reference) == (PLAN, LAUNCH, REFERENCE), 'Unexpected E449 pins '+str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (TARGET, SOURCE)),
            'Run from game/ with checkout-local packages')
    base, groups, files = read_plan(SOURCE)
    require(fingerprint([base, groups, files]) == prior.PLAN and dual_queue.plan(SOURCE)[1] == prior.LAUNCH,
            'Changed E428 manifest or launch')
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        extracted = Path(tmp)/'check'
        if check:
            members(SOURCE, base, files)
            return verify(TARGET, base, files, extracted)
        if os.path.lexists(TARGET):
            raise FileExistsError(TARGET)
        root = Path(tmp)/TARGET.name
        assemble(root, base, files)
        pins = verify(root, base, files, extracted)
        (root/'overlay').rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return pins


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--check', action='store_true')
    print(json.dumps(build(p.parse_args().check), indent=2))
