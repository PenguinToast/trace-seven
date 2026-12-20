"""E542. Four sustained 103,680-game Scratch continuations from E475.

Build once from game/, then pass --check to verify. --deals independently
reproduces the four complete chance streams with Bun. Each remote worker
also checks its generated streams before either learner starts training.
"""
import argparse
from hashlib import sha256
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
from ordered_curve_plan import PREFIX
from queue_span import EXE, MID, PARENTS, PAST, PAST_SHA, ROUNDS, SCRIPTS, SEEDS, SIM, WORKLOADS, job
from segment_plan import control_reference, members, read_plan, windows_json
import span_parents
import span_rate
import warm_plan as previous

TARGET = Path('.neural/cloud-span-e542')
BINARY = Path('.neural/linux-e534/trace7-sim')
REFERENCE = previous.REFERENCE
REGISTRATIONS = '533c571480d8d364e5c951900c397ed93a82ad1ee8e3e28e6c138fae88d1da09'
WORKERS = (*previous.WORKERS[:2], 'queue_span.py', 'span_window.py', *previous.WORKERS[2:])
PLAN = '04181124d0a9ef0cf379ae3d4cb3c076768c9e468c75b461257cb76e28a2f1ec'
LAUNCH = 'a95db379f1ba98526759625936337e7653eab336d9ee6a5c2a2fddc0eb379e6e'


def jobs():
    return [job([PREFIX+'native_trial.py', '.neural/'+name, '--window-curve', '240',
                 '--scratch', previous.parent_file(name), '--past', PAST, '--exe', EXE]) for name in SEEDS]


def overlay(folder):
    base, groups, files = read_plan(previous.TARGET)
    require(fingerprint([base, groups, files]) == previous.PLAN
            and dual_queue.plan(previous.TARGET)[1] == previous.LAUNCH
            and files[previous.EXE] == previous.SIM and files[PAST] == PAST_SHA
            and all(files[PREFIX+k] == v for k, v in previous.SCRIPTS.items()), 'Changed E475 package')
    remove = {previous.EXE, PREFIX+'warm_rate.py', *(previous.parent_file(k) for k in previous.SEEDS)}
    members(previous.TARGET, base, files, overlay=folder, replace=remove)
    expected = {k: v for k, v in files.items() if k not in remove}
    require([k for k in expected if k.endswith('.pt')] == [PAST], 'Unexpected weights')
    additions = {EXE: BINARY.read_bytes(),
                 PREFIX+'warm_rate.py': (HERE/'span_rate.py').read_bytes().replace(b'\r\n', b'\n'),
                 PREFIX+'span_parents.py': (HERE/'span_parents.py').read_bytes().replace(b'\r\n', b'\n')}
    for name, pin in PARENTS.items():
        parent = span_parents.parent_bytes(name)
        require(digest(parent) == pin and pin != PAST_SHA, 'Wrong parent')
        additions[previous.parent_file(name)] = parent
    require(digest(additions[EXE]) == SIM and not expected.keys() & additions.keys(), 'Wrong span inputs')
    for name, body in additions.items():
        p = folder/name
        p.parent.mkdir(parents=True, exist_ok=True)
        with p.open('xb') as dest:
            dest.write(body)
        expected[name] = digest(body)
    require(all(expected[PREFIX+k] == v for k, v in SCRIPTS.items()), 'Changed continuation recipe')
    return base, expected


SOURCE, rate = previous.TARGET, span_rate
EXPECTED_SEEDS = {'span-a': (769, 773), 'span-b': (787, 797)}


def schedule(label, raw, study=None):
    study = study or sys.modules[__name__]
    require(digest(raw) == study.WORKLOADS[label], 'Wrong chance schedule')
    rows = json.loads(raw)['rounds']
    require(len(rows) == study.ROUNDS and all(row['seed'] == f'{label}/{i}/0'
            and row['games'] == len(row['pairs']) == 432 for i, row in enumerate(rows)), 'Wrong rotation')
    h = sha256(b'[')
    for i, row in enumerate(rows):
        if i:
            h.update(b',')
        h.update(json.dumps(row['pairs'], separators=(',', ':')).encode())
    h.update(b']')
    require(h.hexdigest() == study.REGISTRATIONS, 'Changed registrations')


def verify(root, base, expected, extracted, deals, study=None):
    study = study or sys.modules[__name__]
    plan, lanes, files = read_plan(root)
    require(plan == dict(base, jobs=study.jobs(), inputs=plan['inputs']) and files == expected
            and lanes == [[k] for k in study.SEEDS] and (study.ROUNDS, study.MID) == (240, 120)
            and study.SEEDS == study.rate.SEEDS == study.EXPECTED_SEEDS
            and set(study.WORKLOADS) == {f'{k}-{i}' for k in study.SEEDS for i in range(2)}
            and len(set(study.WORKLOADS.values())) == 4 and len(set(study.PARENTS.values())) == 2
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed sustained learning plan')
    members(root, plan, files, overlay=extracted)
    source = extracted/'.neural/bounded-ab-source'
    require(control_reference(source, 'controls.py') == study.REFERENCE, 'Changed panel controls')
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == study.WORKERS, 'Changed worker modules')
    if deals:
        for label in study.WORKLOADS:
            schedule(label, subprocess.check_output(['bun', source/'bench/rust/policy_probe.ts', '--seed', label,
                                                     '--rounds', str(study.ROUNDS), '--shards', '1', '--shard', '0']), study)
    pins = dict(plan=fingerprint([plan, lanes, files]), launch=launch, inputs=plan['inputs'],
                files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size)
    require((pins['plan'], launch) == (study.PLAN, study.LAUNCH), 'Unexpected '+study.TARGET.name+' pins '+str(pins))
    return pins


def build(check=False, deals=False, *, study=None):
    study = study or sys.modules[__name__]
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == p.absolute()
            for p in (study.TARGET, study.BINARY, study.SOURCE)), 'Expected local game/ checkout')
    if not check and os.path.lexists(study.TARGET):
        raise FileExistsError(study.TARGET)
    with tempfile.TemporaryDirectory(dir=study.TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/study.TARGET.name
        folder = root/'overlay'
        base, files = study.overlay(folder)
        if check:
            return verify(study.TARGET, base, files, Path(tmp)/'check', deals, study)
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in study.jobs()], files, folder/'bun')
        (root/'lanes.json').write_bytes(windows_json([[k] for k in study.SEEDS]))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(root, base, files, Path(tmp)/'check', deals, study)
        folder.rename(Path(tmp)/'assembled')
        root.rename(study.TARGET)
        return pins


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--check', action='store_true')
    p.add_argument('--deals', action='store_true')
    args = p.parse_args()
    print(json.dumps(build(args.check, args.deals)))
