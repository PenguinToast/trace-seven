"""Build E465 from E428 with the E459 simulator. Run from game/ with Bun available."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import actor_mix
import cloud_queue
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
import ordered_curve_plan as prior
from queue_mix import EXE, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job
from segment_plan import control_reference, members, read_plan, windows_json
import tail_plan


SOURCE = prior.TARGET
TARGET = Path('.neural/cloud-mix-e465')
BINARY = tail_plan.BINARY
REGISTRATIONS = prior.REGISTRATIONS
WORKERS = (*tail_plan.WORKERS[:2], 'queue_mix.py', *tail_plan.WORKERS[2:])
PLAN = '16c422e09997caca127c10da0e0916b3799fc295c23cfc7e678ce9eecabbe5d7'
LAUNCH = 'cae7a9ad2887804a5a6cb743c256f40e577ed9962a293fa416827c32a56d4978'
REFERENCE = '698ad555af199670d8ee2db9e176ee77374b3a2869ba9483a732ec9d041cd1e3'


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
            'Changed E465 package or jobs')
    members(root, plan, actual, overlay=extracted)
    reference = control_reference(extracted/'.neural/bounded-ab-source', 'controls.py')
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == WORKERS and ROUNDS == 40
            and list(SEEDS.items()) == [('mix-a', (659, 659)), ('mix-b', (661, 661))]
            and TREATMENT == {'mix-a': 1, 'mix-b': 0} and len(set(WORKLOADS.values())) == 2
            and set(WORKLOADS) == {f'{k}-{i}' for k in SEEDS for i in (0, 1)}, 'Changed E465 assignments')
    for name in SEEDS:
        label = name+'-0'
        probe = extracted/'.neural/bounded-ab-source/bench/rust/policy_probe.ts'
        raw = subprocess.check_output(['bun', probe, '--seed', label, '--rounds', str(ROUNDS),
                                       '--shards', '1', '--shard', '0'])
        require(digest(raw) == WORKLOADS[label] == WORKLOADS[name+'-1'], 'Changed chance schedule')
    pins = dict(plan=fingerprint([plan, groups, actual]), launch=launch, inputs=plan['inputs'],
                simulator=SIM, reference=reference, files=len(actual))
    require((pins['plan'], launch, reference) == (PLAN, LAUNCH, REFERENCE), 'Unexpected E465 pins '+str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (SOURCE, TARGET, BINARY)),
            'Expected checkout-local paths from game/')
    plan, lanes, files = read_plan(SOURCE)
    require(fingerprint([plan, lanes, files]) == prior.PLAN and dual_queue.plan(SOURCE)[1] == prior.LAUNCH
            and files[prior.EXE] == prior.SIM and EXE not in files and prior.PREFIX+'actor_mix.py' not in files
            and all(files[prior.PREFIX+k] == sha for k, sha in prior.SCRIPTS.items()),
            'Changed E428 training code or source package')
    expected = files.copy()
    del expected[prior.EXE]
    expected[EXE] = SIM
    expected.update({prior.PREFIX+k: v for k, v in SCRIPTS.items()})
    credit = (HERE/'actor_mix.py').read_bytes().replace(b'\r\n', b'\n')
    require(digest(credit) == SCRIPTS['actor_mix.py'] and digest(BINARY.read_bytes()) == SIM,
            'Changed committed credit or simulator')
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root, overlay, extracted = (Path(tmp)/k for k in (TARGET.name, 'worker', 'check'))
        if check:
            members(SOURCE, plan, files)
            return verify(TARGET, plan, expected, extracted)
        if os.path.lexists(TARGET):
            raise FileExistsError(TARGET)
        members(SOURCE, plan, files, overlay=overlay, replace={prior.EXE})
        path = overlay/prior.PREFIX/'native.py'
        path.write_bytes(actor_mix.inject(path.read_bytes()))
        for name, data in ((prior.PREFIX+'actor_mix.py', credit), (EXE, BINARY.read_bytes())):
            with (overlay/name).open('xb') as out:
                out.write(data)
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
