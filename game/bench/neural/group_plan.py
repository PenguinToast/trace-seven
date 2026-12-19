"""E549. Matched Scratch exploration settings with simultaneous warm development panels.

Run once from game/ with Bun on PATH. Use --check for the sealed plan.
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
import group_entropy as entropy
from index_replicates import fingerprint
from ordered_curve_plan import PREFIX
from queue_group import EXE, PARENTS, PAST, PAST_SHA, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job
from segment_plan import control_reference, members, read_plan, windows_json
import span_plan as source
from warm_plan import parent_file, REFERENCE, REGISTRATIONS, WORKERS as BASE


TARGET = Path('.neural/cloud-group-e549')
WORKERS = (*BASE[:2], 'queue_group.py', 'group_panels.py', *BASE[2:])
PLAN = '488d234d4a3c5a1752693739bb89217ce902cf806a618a350aa2cca64fe70896'
LAUNCH = '4391377e35bad477b9204a80ecdaff997d362548037327198ddca222d2d84cd6'


def jobs():
    return [job([PREFIX+'native_trial.py', '.neural/'+name, '--window-curve', '40',
                 '--scratch', parent_file(name), '--past', PAST, '--exe', EXE]) for name in SEEDS]


def overlay(folder):
    base, lanes, files = read_plan(source.TARGET)
    require(fingerprint([base, lanes, files]) == source.PLAN and dual_queue.plan(source.TARGET)[1] == source.LAUNCH
            and files[EXE] == SIM and files[PAST] == PAST_SHA, 'Changed E542 package')
    members(source.TARGET, base, files, overlay=folder)
    expected = files.copy()
    for initial, name in zip(source.SEEDS, SEEDS, strict=True):
        old, new = parent_file(initial), parent_file(name)
        require(new not in files and files[old] == PARENTS[name] == entropy.PARENTS[name]['checkpoint'],
                'Unexpected E475 weights')
        (folder/new).parent.mkdir()
        (folder/old).rename(folder/new)
        expected[new] = expected.pop(old)
    for name, data in [('native.py', entropy.inject((folder/PREFIX/'native.py').read_bytes())),
                       ('warm_rate.py', Path(entropy.__file__).read_bytes().replace(b'\r\n', b'\n'))]:
        (folder/PREFIX/name).write_bytes(data)
        expected[PREFIX+name] = digest(data)
    require(all(expected[PREFIX+k] == v for k, v in SCRIPTS.items()), 'Changed exploration settings')
    return base, expected


def verify(root, base, expected, dest):
    plan, lanes, files = read_plan(root)
    require(plan == dict(base, jobs=jobs(), inputs=plan['inputs']) and files == expected
            and lanes == [[k] for k in SEEDS] and SEEDS == entropy.SEEDS and ROUNDS == 40
            and TREATMENT == entropy.TREATMENT and len(set(WORKLOADS.values())) == 2
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed entropy trial')
    members(root, plan, files, overlay=dest)
    src = dest/'.neural/bounded-ab-source'
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == WORKERS
            and control_reference(src, 'controls.py') == REFERENCE, 'Changed panel runner or controls')
    for name in SEEDS:
        raw = subprocess.check_output(['bun', src/'bench/rust/policy_probe.ts', '--seed', name+'-0',
                                       '--rounds', str(ROUNDS), '--shards', '1', '--shard', '0'])
        rows = json.loads(raw)['rounds']
        require(digest(raw) == WORKLOADS[name+'-0'] == WORKLOADS[name+'-1'] and len(rows) == ROUNDS
                and all(r['seed'] == f'{name}-0/{i}/0' and r['games'] == len(r['pairs']) == 432
                        for i, r in enumerate(rows))
                and digest(json.dumps([r['pairs'] for r in rows], separators=(',', ':')).encode()) == REGISTRATIONS,
                'Changed deal streams or registrations')
    pins = dict(plan=fingerprint([plan, lanes, files]), launch=launch, reference=REFERENCE,
                files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size)
    require((pins['plan'], launch) == (PLAN, LAUNCH), 'E549 pins '+str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == p.absolute() for p in (TARGET, source.TARGET)),
            'Expected canonical game paths')
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as temp:
        folder = Path(temp)/TARGET.name/'overlay'
        base, expected = overlay(folder)
        root = TARGET if check else Path(temp)/TARGET.name
        if not check:
            cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in jobs()], expected, folder/'bun')
            (root/'lanes.json').write_bytes(windows_json([[k] for k in SEEDS]))
            (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(root, base, expected, Path(temp)/'check')
        if not check:
            folder.rename(Path(temp)/'assembled')
            root.rename(TARGET)
        return pins


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check)))
