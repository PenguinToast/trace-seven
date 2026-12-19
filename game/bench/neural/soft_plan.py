"""Build E484 from E428 with the E481 simulator. Run from game/ with Bun available."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import soft_overlay
import cloud_queue
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
import ordered_curve_plan as prior
from queue_soft import EXE, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job
from segment_plan import control_reference, members, read_plan, windows_json
import tail_plan


SOURCE = prior.TARGET
TARGET = Path('.neural/cloud-soft-e484')
BINARY = Path('.neural/linux-e481/trace7-sim')
REGISTRATIONS = prior.REGISTRATIONS
WORKERS = (*tail_plan.WORKERS[:2], 'queue_soft.py', *tail_plan.WORKERS[2:])
PLAN = 'b31fc06d6871f13fc6cdb83262ce3f756d7c3357245fa4c58f48ffff8dac1b87'
LAUNCH = 'fce9e120c201edefc7e43a12f2b7dbcd8871f3c48a9e4bbd2b112856b5336e65'
REFERENCE = 'e22ba8e9f7d1c1ca76a5f5f9865d1b73cf9e4ec050aeb3ada8e8bebcaf86b5ae'


def jobs(source):
    result = []
    for old, name in zip(source, SEEDS, strict=True):
        args = old['args']
        require(args[0] == prior.PREFIX+'native_trial.py' and args[2:4] == ['--ordered-curve', '40']
                and args[-1] == prior.EXE, 'Changed E428 job')
        result.append(job([args[0], '.neural/'+name, '--window-curve', *args[3:-1], EXE]))
    return result


def verify(root, inputs, expected, extracted):
    plan, groups, actual = read_plan(root)
    require(actual == expected and groups == [[k] for k in SEEDS]
            and plan == dict(inputs, inputs=plan['inputs'], jobs=jobs(inputs['jobs']))
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(actual, sort_keys=True).encode(),
            'Changed E484 package or jobs')
    members(root, plan, actual, overlay=extracted)
    reference = control_reference(extracted/'.neural/bounded-ab-source', 'controls.py')
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == WORKERS and ROUNDS == 40
            and list(SEEDS.items()) == [('soft-a', (683, 683)), ('soft-b', (691, 691))]
            and TREATMENT == {'soft-a': 1, 'soft-b': 0} and len(set(WORKLOADS.values())) == 2
            and set(WORKLOADS) == {f'{k}-{i}' for k in SEEDS for i in (0, 1)}, 'Changed E484 assignments')
    for name in SEEDS:
        label = name+'-0'
        probe = extracted/'.neural/bounded-ab-source/bench/rust/policy_probe.ts'
        raw = subprocess.check_output(['bun', probe, '--seed', label, '--rounds', str(ROUNDS),
                                       '--shards', '1', '--shard', '0'])
        require(digest(raw) == WORKLOADS[label] == WORKLOADS[name+'-1'], 'Changed chance schedule')
    pins = dict(plan=fingerprint([plan, groups, actual]), launch=launch, inputs=plan['inputs'],
                simulator=SIM, reference=reference, files=len(actual))
    require((pins['plan'], launch, reference) == (PLAN, LAUNCH, REFERENCE), 'Unexpected E484 pins '+str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (SOURCE, TARGET, BINARY)),
            'Expected checkout-local paths from game/')
    plan, lanes, files = read_plan(SOURCE)
    require(fingerprint([plan, lanes, files]) == prior.PLAN and dual_queue.plan(SOURCE)[1] == prior.LAUNCH
            and files[prior.EXE] == prior.SIM and EXE not in files and SIM == digest(BINARY.read_bytes())
            and all(files[prior.PREFIX+k] == sha for k, sha in prior.SCRIPTS.items()),
            'Changed E428 training code or source package')
    expected = files.copy()
    del expected[prior.EXE]
    expected[EXE] = SIM
    expected.update({prior.PREFIX+k: v for k, v in SCRIPTS.items()})
    require(all(files[prior.PREFIX+k] == v and SCRIPTS[k] == soft_overlay.SCRIPTS[k]
                for k, v in soft_overlay.ORIGINAL.items()), 'Unexpected pre-treatment code')
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root, overlay, extracted = (Path(tmp)/k for k in (TARGET.name, 'worker', 'check'))
        if check:
            members(SOURCE, plan, files)
            return verify(TARGET, plan, expected, extracted)
        if os.path.lexists(TARGET):
            raise FileExistsError(TARGET)
        members(SOURCE, plan, files, overlay=overlay, replace={prior.EXE})
        for name in soft_overlay.ORIGINAL:
            path = overlay/prior.PREFIX/name
            path.write_bytes(soft_overlay.overlay(name, path.read_bytes()))
        with (overlay/EXE).open('xb') as out:
            out.write(BINARY.read_bytes())
        queue = [dict(j, inputs=[j['args'][0]]) for j in jobs(plan['jobs'])]
        # build resolves the payload relative to the queue overlay.
        root.mkdir()
        overlay.rename(root/'overlay')
        cloud_queue.build(root, queue, list(expected), root/'overlay/bun')
        (root/'lanes.json').write_bytes(windows_json([[k] for k in SEEDS]))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(root, plan, expected, extracted)
        (root/'overlay').rename(overlay)
        root.rename(TARGET)
        return pins


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--check', action='store_true')
    print(json.dumps(build(p.parse_args().check), indent=2))
