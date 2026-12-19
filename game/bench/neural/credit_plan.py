"""Build paired single-factor experiments from the sealed E428 package."""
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
from segment_plan import control_reference, members, read_plan, windows_json


SOURCE = prior.TARGET


def jobs(study, source):
    result = []
    for old, name in zip(source, study.SEEDS, strict=True):
        args = old['args']
        require(args[0] == prior.PREFIX+'native_trial.py' and args[2:4] == ['--ordered-curve', '40']
                and args[-1] == prior.EXE, 'Changed E428 job')
        result.append(study.job([args[0], '.neural/'+name, '--window-curve', *args[3:-1], study.EXE]))
    return result


def verify(study, root, inputs, expected, extracted):
    plan, groups, actual = read_plan(root)
    require(actual == expected and groups == [[k] for k in study.SEEDS]
            and plan == dict(inputs, inputs=plan['inputs'], jobs=jobs(study, inputs['jobs']))
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(actual, sort_keys=True).encode(),
            'Changed credit package or jobs')
    members(root, plan, actual, overlay=extracted)
    reference = control_reference(extracted/'.neural/bounded-ab-source', 'controls.py')
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == study.WORKERS and study.ROUNDS == 40
            and list(study.SEEDS.items()) == study.EXPECTED
            and study.TREATMENT == {name: 1-i for i, name in enumerate(study.SEEDS)} and len(set(study.WORKLOADS.values())) == 2
            and set(study.WORKLOADS) == {f'{k}-{i}' for k in study.SEEDS for i in (0, 1)}, 'Changed credit assignments')
    for name in study.SEEDS:
        label = name+'-0'
        probe = extracted/'.neural/bounded-ab-source/bench/rust/policy_probe.ts'
        raw = subprocess.check_output(['bun', probe, '--seed', label, '--rounds', str(study.ROUNDS),
                                       '--shards', '1', '--shard', '0'])
        require(digest(raw) == study.WORKLOADS[label] == study.WORKLOADS[name+'-1'], 'Changed chance schedule')
    pins = dict(plan=fingerprint([plan, groups, actual]), launch=launch, inputs=plan['inputs'],
                simulator=study.SIM, reference=reference, files=len(actual))
    require((pins['plan'], launch, reference) == (study.PLAN, study.LAUNCH, study.REFERENCE), 'Unexpected credit pins '+str(pins))
    return pins


def build(study, check=False):
    credit_name = study.CREDIT.__name__ + '.py'
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (SOURCE, study.TARGET, study.BINARY)),
            'Expected checkout-local paths from game/')
    plan, lanes, files = read_plan(SOURCE)
    require(fingerprint([plan, lanes, files]) == prior.PLAN and dual_queue.plan(SOURCE)[1] == prior.LAUNCH
            and files[prior.EXE] == prior.SIM and study.EXE not in files and prior.PREFIX+credit_name not in files
            and all(files[prior.PREFIX+k] == sha for k, sha in prior.SCRIPTS.items()),
            'Changed E428 training code or source package')
    expected = files.copy()
    del expected[prior.EXE]
    expected[study.EXE] = study.SIM
    expected.update({prior.PREFIX+k: v for k, v in study.SCRIPTS.items()})
    extras = {name: (HERE/name).read_bytes().replace(b'\r\n', b'\n')
              for name in (credit_name, *getattr(study, 'EXTRAS', ()))}
    require(all(prior.PREFIX+k not in files and digest(v) == study.SCRIPTS[k] for k, v in extras.items())
            and digest(study.BINARY.read_bytes()) == study.SIM, 'Changed experiment module or simulator')
    with tempfile.TemporaryDirectory(dir=study.TARGET.parent.resolve()) as tmp:
        root, overlay, extracted = (Path(tmp)/k for k in (study.TARGET.name, 'worker', 'check'))
        if check:
            members(SOURCE, plan, files)
            return verify(study, study.TARGET, plan, expected, extracted)
        if os.path.lexists(study.TARGET):
            raise FileExistsError(study.TARGET)
        members(SOURCE, plan, files, overlay=overlay, replace={prior.EXE})
        path = overlay/prior.PREFIX/getattr(study, 'PATCH', 'native.py')
        path.write_bytes(study.CREDIT.inject(path.read_bytes()))
        additions = {prior.PREFIX+k: v for k, v in extras.items()}
        additions[study.EXE] = study.BINARY.read_bytes()
        for name, data in additions.items():
            with (overlay/name).open('xb') as out:
                out.write(data)
        queue = [dict(j, inputs=[j['args'][0]]) for j in jobs(study, plan['jobs'])]
        # build resolves the payload relative to the queue overlay.
        root.mkdir()
        overlay.rename(root/'overlay')
        cloud_queue.build(root, queue, list(expected), root/'overlay/bun')
        (root/'lanes.json').write_bytes(windows_json([[k] for k in study.SEEDS]))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(study, root, plan, expected, extracted)
        (root/'overlay').rename(overlay)
        root.rename(study.TARGET)
        return pins
