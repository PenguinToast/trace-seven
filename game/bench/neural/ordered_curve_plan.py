"""E428. Assemble longer Scratch runs from the original E398 training package.

From game/ run python -B bench/neural/ordered_curve_plan.py, then --check.
The operator reconstructs all input and control hashes without importing torch.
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
import curve_plan as original
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
import ordered_learner
from queue_ordered_curve import EXE, ROUNDS, SCRIPTS, SEEDS, SIM, WORKLOADS
from segment_plan import control_reference, members, read_plan, windows_json


SOURCE = original.TARGET
TARGET = Path('.neural/cloud-ordered-curve-e428')
BINARY = Path('.neural/linux-e424/trace7-sim')
PREFIX = '.neural/bounded-ab-source/bench/neural/'
EXTRA = ('ordered_learner.py', 'link_reduce.py', 'menu_pointer.py', 'catalogue_bags.py')
WORKERS = (*original.WORKERS[:2], 'queue_ordered_curve.py', *original.WORKERS[2:])
REGISTRATIONS = original.REGISTRATIONS
PLAN = '8208117a5eefd8746a88c43e8486dd92a65313dee69095203ef6cedf34a1fe50'
LAUNCH = '521be9d90e2cb0ce7cd63f96951a05911bf5f5045950fd2ca73fcdf7cd0e3e96'
REFERENCE = '698ad555af199670d8ee2db9e176ee77374b3a2869ba9483a732ec9d041cd1e3'


def jobs(source):
    result = []
    for old, name in zip(source, SEEDS, strict=True):
        args = old['args']
        require(args[0] == PREFIX+'native_trial.py' and args[2:5] == ['--curve-rounds', '40', '--scratch']
                and args[6::2] == ['--past', '--exe'] and args[-1] == original.EXE,
                'Changed E398 jobs')
        path = '.neural/'+name
        result.append(dict(name=name, args=[args[0], path, '--ordered-curve', *args[3:-1], EXE],
                           outputs=[path, path+'-controls']))
    return result


def modules():
    for name in EXTRA:
        path = HERE/name
        require(path.resolve(strict=True) == path and path.is_file(), 'Expected local ordered PPO module')
        data = path.read_bytes().replace(b'\r\n', b'\n')
        compile(data, name, 'exec')
        yield name, data


def expected(files):
    require(files[original.EXE] == original.SIM and EXE not in files
            and all(files[PREFIX+k] == sha for k, sha in ordered_learner.ORIGINAL.items())
            and all(PREFIX+k not in files for k in EXTRA), 'Unexpected E398 training source')
    result = files.copy()
    del result[original.EXE]
    result[EXE] = SIM
    result.update({PREFIX+k: SCRIPTS[k] for k in ordered_learner.ORIGINAL})
    result.update({PREFIX+k: digest(data) for k, data in modules()})
    require(all(result[PREFIX+k] == sha for k, sha in SCRIPTS.items()), 'Changed ordered PPO modules')
    return result


def assemble(root, base, files):
    overlay = root/'overlay'
    members(SOURCE, base, files, overlay=overlay, replace={original.EXE})
    require(BINARY.resolve(strict=True) == BINARY.absolute(), 'Expected a local simulator')
    binary = BINARY.read_bytes()
    require(digest(binary) == SIM, 'Changed E424 simulator')
    with (overlay/EXE).open('xb') as f:
        f.write(binary)
    for name in ordered_learner.ORIGINAL:
        path = overlay/PREFIX/name
        path.write_bytes(ordered_learner.inject(name, path.read_bytes()))
    for name, data in modules():
        with (overlay/PREFIX/name).open('xb') as f:
            f.write(data)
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
            'Changed training inputs, workers or assignments')
    members(root, plan, actual, overlay=extracted)
    reference = control_reference(extracted/'.neural/bounded-ab-source', 'controls.py')
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == WORKERS and ROUNDS == 40
            and set(WORKLOADS) == {f'{k}-{i}' for k in SEEDS for i in (0, 1)}
            and len({s for pair in SEEDS.values() for s in pair}) == len(set(WORKLOADS.values())) == 4,
            'Changed harness or duplicate streams')
    pins = dict(plan=fingerprint([plan, groups, actual]), launch=launch, inputs=plan['inputs'],
                files=len(actual), simulator=SIM, reference=reference)
    require((pins['plan'], launch, reference) == (PLAN, LAUNCH, REFERENCE), 'Unexpected E428 pins '+str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (TARGET, SOURCE)),
            'Run from game/ with checkout-local packages')
    base, groups, files = read_plan(SOURCE)
    require(fingerprint([base, groups, files]) == original.PLAN and dual_queue.plan(SOURCE)[1] == original.LAUNCH,
            'Changed E398 manifest or launch')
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
