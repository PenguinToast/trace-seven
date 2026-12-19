"""Assemble E475 from the original E428 inputs and two authenticated parents.

From game/ with Bun on PATH, use python -IB bench/neural/warm_plan.py
then --check. A new plan keeps the two parent states in separate paths.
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
from queue_warm import EXE, PARENTS, PAST, PAST_SHA, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job
from segment_plan import control_reference, members, read_plan, windows_json
import tail_plan
from warm_parents import parent_bytes
import warm_rate


SOURCE = prior.TARGET
TARGET = Path('.neural/cloud-warm-e475')
BINARY = tail_plan.BINARY
REGISTRATIONS = prior.REGISTRATIONS
WORKERS = (*tail_plan.WORKERS[:2], 'queue_warm.py', *tail_plan.WORKERS[2:])
PLAN = '27ebe3b1ad57b2809e8bb2c8a231db97ea448fd5e5e5297ca3e828ce29509f8c'
LAUNCH = '8bc57ba744bd7f9fa9da75539efe7a7627305404d692d539d8b4a43c0abc173c'
REFERENCE = '698ad555af199670d8ee2db9e176ee77374b3a2869ba9483a732ec9d041cd1e3'


def parent_file(name):
    return f'.neural/study/{name}/parent.pt'


def jobs(old):
    result = []
    for original, name in zip(old, SEEDS, strict=True):
        args = original['args']
        require(args[0] == prior.PREFIX+'native_trial.py' and args[2:5] == ['--ordered-curve', '40', '--scratch']
                and args[6:] == ['--past', PAST, '--exe', prior.EXE], 'Changed E428 experiment')
        result.append(job([args[0], '.neural/'+name, '--window-curve', *args[3:5], parent_file(name),
                           *args[6:-1], EXE]))
    return result


def overlay(directory):
    base, lanes, files = read_plan(SOURCE)
    require(fingerprint([base, lanes, files]) == prior.PLAN and dual_queue.plan(SOURCE)[1] == prior.LAUNCH
            and files[prior.EXE] == prior.SIM and files[PAST] == PAST_SHA
            and all(files[prior.PREFIX+k] == v for k, v in prior.SCRIPTS.items()), 'Changed E428 package')
    # Only the reserved evaluation rival survives from the old model inputs.
    omit = {prior.EXE, *(k for k in files if k.endswith('.pt') and k != PAST)}
    extra = {EXE: BINARY.read_bytes(), prior.PREFIX+'warm_rate.py': (HERE/'warm_rate.py').read_bytes().replace(b'\r\n', b'\n')}
    require(digest(extra[EXE]) == SIM and len(omit) == 3, 'Changed E459 or original weights')
    for name, (seed, same) in SEEDS.items():
        raw = parent_bytes(seed)
        require(seed == same and digest(raw) == PARENTS[name], 'Changed warm parent')
        extra[parent_file(name)] = raw
    require(not files.keys() & extra.keys(), 'E475 path collision')
    members(SOURCE, base, files, overlay=directory, replace=omit)
    for name, body in extra.items():
        p = directory/name
        p.parent.mkdir(exist_ok=True, parents=True)
        with p.open('xb') as out:
            out.write(body)
    expected = {k: v for k, v in files.items() if k not in omit} | {k: digest(v) for k, v in extra.items()}
    key = prior.PREFIX+'native.py'
    script = directory/key
    script.write_bytes(warm_rate.inject(script.read_bytes()))
    expected[key] = digest(script.read_bytes())
    require(all(expected[prior.PREFIX+k] == v for k, v in SCRIPTS.items()), 'Changed E475 worker')
    return base, expected


def verify(root, base, expected, extracted):
    plan, lanes, files = read_plan(root)
    require(files == expected and lanes == [[k] for k in SEEDS]
            and plan == dict(base, inputs=plan['inputs'], jobs=jobs(base['jobs']))
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed warm assignments or input bytes')
    members(root, plan, files, overlay=extracted)
    source = extracted/'.neural/bounded-ab-source'
    reference = control_reference(source, 'controls.py')
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == WORKERS and ROUNDS == 40
            and list(SEEDS.items()) == [('warm-a', (673, 673)), ('warm-b', (677, 677))]
            and TREATMENT == {'warm-a': 1, 'warm-b': 0} and len(set(WORKLOADS.values())) == 2
            and len(WORKLOADS) == 4, 'Changed E475 pair design')
    for name in SEEDS:
        probe = source/'bench/rust/policy_probe.ts'
        raw = subprocess.check_output(['bun', probe, '--seed', name+'-0', '--rounds', str(ROUNDS),
                                       '--shards', '1', '--shard', '0'])
        require(digest(raw) == WORKLOADS[name+'-0'] == WORKLOADS[name+'-1'], 'Changed paired chance stream')
    pins = dict(plan=fingerprint([plan, lanes, files]), launch=launch, reference=reference,
                inputs=plan['inputs'], files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size)
    require((pins['plan'], launch, reference) == (PLAN, LAUNCH, REFERENCE), 'Unexpected E475 pins '+str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (SOURCE, TARGET, BINARY)),
            'Expected local game/ checkout')
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/TARGET.name
        folder = root/'overlay'
        base, files = overlay(folder)
        if check:
            return verify(TARGET, base, files, Path(tmp)/'check')
        specs = jobs(base['jobs'])
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in specs], files, folder/'bun')
        (root/'lanes.json').write_bytes(windows_json([[k] for k in SEEDS]))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(root, base, files, Path(tmp)/'check')
        folder.rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return pins


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
