"""E834. Retain the authenticated E449 stack for the delayed conversion test.

From game/ run with the operator's standard Python. No worker or GPU
lease is required to build or --check the exact pair.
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
import late_origins as origins
from queue_late import EXE, PARENTS, ROUNDS, SCRATCH, SEEDS, SIM, WORKLOADS, job
from segment_plan import control_reference, members, read_plan, windows_json
import window_plan as baseline


SOURCE = baseline.TARGET
TARGET = Path('.neural/cloud-late-e834')
WORKERS = (*baseline.WORKERS[:2], 'queue_late.py', *baseline.WORKERS[2:])
REFERENCE = baseline.REFERENCE
REGISTRATIONS = baseline.REGISTRATIONS
PAST = '.neural/long-d/horizon-past.pt'
OLDER = ('.neural/long-f/horizon-scratch.pt', '.neural/long-f/scratch-245760.pt')
PLAN = '6801759bd1638e508ce5b28c4ddb3533118ee910cf359e43df9afc21a67be39c'
LAUNCH = '5969311143ab396ecd013b5e3605284796f12a8f0dd2f19f02df17784ad01ca2'


def jobs(base):
    out = []
    for original, name, old in zip(base['jobs'], SEEDS, baseline.SEEDS, strict=True):
        a = original['args']
        require(original['name'] == old and a[1:] == ['.neural/'+old, '--window-curve', '40',
                '--scratch', OLDER[0], '--past', PAST, '--exe', EXE] and SEEDS[name] == baseline.SEEDS[old]
                and all(WORKLOADS[f'{name}-{slot}'] == baseline.WORKLOADS[f'{old}-{slot}']
                        for slot in range(2)), 'Changed control job, optimizer seeds or deals')
        out.append(job([a[0], '.neural/'+name, *a[2:5], SCRATCH[name], *a[6:]]))
    return out


def changes(files):
    require(files[EXE] == SIM == baseline.SIM and EXE == baseline.EXE and ROUNDS == baseline.ROUNDS == 40
            and tuple(SEEDS) == cloud_queue.LATE and all(k in files for k in OLDER), 'Changed E449 inputs')
    data = {}
    for name, origin in zip(SEEDS, origins.PARENTS, strict=True):
        key = SCRATCH[name]
        raw = origins.parent_bytes(origin)
        require(key == f'.neural/study/{name}/parent.pt' and key not in files and digest(raw) == PARENTS[name],
                'Changed delayed origin')
        data[key] = raw
    return data


def assemble(folder, base, files, extra):
    overlay = folder/'overlay'
    members(SOURCE, base, files, overlay=overlay, replace=set(OLDER))
    for k, v in extra.items():
        (overlay/k).parent.mkdir(parents=True)
        with (overlay/k).open('xb') as out:
            out.write(v)
    names = (set(files)-set(OLDER)) | set(extra)
    cloud_queue.build(folder, [dict(j, inputs=[j['args'][0]]) for j in jobs(base)], names, overlay/'bun')
    (folder/'lanes.json').write_bytes(windows_json([[k] for k in SEEDS]))
    (folder/'jobs.json').write_bytes(windows_json(read_plan(folder)[0]))


def verify(folder, base, files, extra, extracted):
    plan, groups, actual = read_plan(folder)
    expected = {k: v for k, v in files.items() if k not in OLDER} | {k: digest(v) for k, v in extra.items()}
    require(plan == dict(base, inputs=plan['inputs'], jobs=jobs(base))
            and groups == [[k] for k in SEEDS] and actual == expected
            and (folder/'jobs.json').read_bytes() == windows_json(plan)
            and (folder/'lanes.json').read_bytes() == windows_json(groups)
            and (folder/'files.json').read_bytes() == json.dumps(actual, sort_keys=True).encode(),
            'Changed late switch inputs or assignment')
    members(folder, plan, actual, overlay=extracted)
    reference = control_reference(extracted/'.neural/bounded-ab-source', 'controls.py')
    _, launch, payload = dual_queue.plan(folder)
    require(tuple(p.name for p in payload[2:]) == WORKERS and reference == REFERENCE,
            'Changed harness or development control key')
    pins = dict(plan=fingerprint([plan, groups, actual]), launch=launch, inputs=plan['inputs'],
                files=len(actual), simulator=SIM, reference=reference)
    require((pins['plan'], launch) == (PLAN, LAUNCH), 'Unexpected E834 pins '+str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (TARGET, SOURCE)),
            'Expected checkout-local packages')
    base, groups, files = read_plan(SOURCE)
    require(fingerprint([base, groups, files]) == baseline.PLAN and dual_queue.plan(SOURCE)[1] == baseline.LAUNCH,
            'Changed early switch reference')
    extra = changes(files)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        extracted = Path(tmp)/'check'
        if check:
            members(SOURCE, base, files)
            return verify(TARGET, base, files, extra, extracted)
        if os.path.lexists(TARGET):
            raise FileExistsError(TARGET)
        root = Path(tmp)/TARGET.name
        assemble(root, base, files, extra)
        pins = verify(root, base, files, extra, extracted)
        (root/'overlay').rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return pins


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--check', action='store_true')
    print(json.dumps(build(p.parse_args().check)))
