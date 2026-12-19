"""Build or check the E455 matched exploration pilot from the frozen E428 package.

Use python -B bench/neural/tail_plan.py [--check] from game/ with Bun on PATH.
The sampling treatment is training-only. Keep an independent control reference
because even a guarded change to arena.py affects the evaluation code hash.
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
import cloud_queue
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
import ordered_curve_plan as prior
import tail_policy
import window_plan
from queue_tail import TREATMENT, EXE, ROUNDS, SCRIPTS, SEEDS, SIM, WORKLOADS, job
from segment_plan import control_reference, members, read_plan, windows_json

SOURCE = prior.TARGET
TARGET = Path('.neural/cloud-tail-e455')
BINARY = Path('.neural/linux-e459/trace7-sim')
REFERENCE = '57d70ccce99c3f75826e3a674a54bb7968ae9e211d467699251d4a93c86b926f'
REGISTRATIONS = prior.REGISTRATIONS
WORKERS = (*window_plan.WORKERS[:2], 'queue_tail.py', *window_plan.WORKERS[2:])
PLAN = 'ed5eebd307e86fc145fd4f4489cc1f708b60551730c8058de6659eb18be74fbd'
LAUNCH = '2ea6c7ac8abc2fbfae03425b0e7a2797f1e3ba5893bf6d8ec0bfc6cb01361b4f'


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
            and prior.PREFIX+'tail_policy.py' not in files
            and all(files[prior.PREFIX+k] == sha for k, sha in (prior.SCRIPTS | tail_policy.ORIGINAL).items()), 'Changed E428 worker')
    result = files.copy()
    del result[prior.EXE]
    result[EXE] = SIM
    result.update({prior.PREFIX+k: sha for k, sha in SCRIPTS.items()})
    return result


def assemble(root, base, files):
    overlay = root/'overlay'
    members(SOURCE, base, files, overlay=overlay, replace={prior.EXE})
    require(BINARY.resolve(strict=True) == BINARY.absolute(), 'Expected a local simulator')
    binary = BINARY.read_bytes()
    require(binary.startswith(b'\x7fELF') and digest(binary) == SIM, 'Changed E459 simulator')
    with (overlay/EXE).open('xb') as out:
        out.write(binary)
    for name in tail_policy.ORIGINAL:
        path = overlay/prior.PREFIX/name
        path.write_bytes(tail_policy.inject(name, path.read_bytes()))
    policy = HERE/'tail_policy.py'
    require(policy.resolve(strict=True) == policy, 'Expected a local training policy')
    with (overlay/prior.PREFIX/'tail_policy.py').open('xb') as out:
        out.write(policy.read_bytes().replace(b'\r\n', b'\n'))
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
            'Changed exploration inputs or assignment')
    members(root, plan, actual, overlay=extracted)
    reference = control_reference(extracted/'.neural/bounded-ab-source', 'controls.py')
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == WORKERS and ROUNDS == 40
            and set(WORKLOADS) == {f'{k}-{i}' for k in SEEDS for i in (0, 1)}
            and SEEDS == {'tail-a': (647, 647), 'tail-b': (653, 653)}
            and TREATMENT == {'tail-a': 1, 'tail-b': 0} and len(set(WORKLOADS.values())) == 2,
            'Changed matched training assignments')
    probe = extracted/'.neural/bounded-ab-source/bench/rust/policy_probe.ts'
    for name in SEEDS:
        label = name+'-0'
        raw = subprocess.check_output(['bun', probe, '--seed', label, '--rounds', str(ROUNDS),
                                       '--shards', '1', '--shard', '0'])
        require(digest(raw) == WORKLOADS[label] == WORKLOADS[name+'-1'], 'Changed paired deals')
    require(reference != prior.REFERENCE, 'Expected separate control namespace')
    pins = dict(plan=fingerprint([plan, groups, actual]), launch=launch, inputs=plan['inputs'],
                files=len(actual), simulator=SIM, reference=reference)
    require((pins['plan'], launch, reference) == (PLAN, LAUNCH, REFERENCE), 'Unexpected E455 pins '+str(pins))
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
