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
import group_entropy as adapter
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
        require(new not in files and files[old] == PARENTS[name] == adapter.PARENTS[name]['checkpoint'],
                'Unexpected E475 weights')
        (folder/new).parent.mkdir()
        (folder/old).rename(folder/new)
        expected[new] = expected.pop(old)
    for name, data in [('native.py', adapter.inject((folder/PREFIX/'native.py').read_bytes())),
                       ('warm_rate.py', Path(adapter.__file__).read_bytes().replace(b'\r\n', b'\n'))]:
        (folder/PREFIX/name).write_bytes(data)
        expected[PREFIX+name] = digest(data)
    require(all(expected[PREFIX+k] == v for k, v in SCRIPTS.items()), 'Changed exploration settings')
    return base, expected


def check_live_graphs(files):
    """A standalone encoder replay does not exercise the first live actor capture."""
    if PREFIX+'shared_epoch.py' in files:
        require(files.get(PREFIX+'inference.py') ==
                '3a6c702910c0a1748eb83dd803489d73ac23d9dbef9b1307540485d3d69770f9',
                'Verify the live actor capture outside inference mode before mixing with PPO graphs')


def verify(root, base, expected, dest, study=None):
    if study is None:
        study = sys.modules[__name__]
    plan, lanes, files = read_plan(root)
    independent = study.TARGET.name in ('cloud-stream-e844', 'cloud-frontier-e849')
    if independent:
        require(study.WORKLOADS == study.adapter.WORKLOADS and len(set(study.WORKLOADS.values())) == 4
                and len({seed for pair in study.SEEDS.values() for seed in pair}) == 4,
                'Expected four independent Scratch streams')
    else:
        require(study.TREATMENT == study.adapter.TREATMENT and len(set(study.WORKLOADS.values())) == 2,
                'Changed paired assignment')
    require(plan == dict(base, jobs=study.jobs(), inputs=plan['inputs']) and files == expected
            and lanes == [[k] for k in study.SEEDS] and study.SEEDS == study.adapter.SEEDS and study.ROUNDS == 40
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed matched trial')
    members(root, plan, files, overlay=dest)
    # Keep the historical failed package readable. New packages must pass
    # with the files actually extracted on the worker, not local imports.
    if study.TARGET.name != 'cloud-shared-e721':
        check_live_graphs(files)
    src = dest/'.neural/bounded-ab-source'
    _, launch, payload = dual_queue.plan(root)
    # E815 changes model.py, a control dependency. Recompute the reference
    # against its own sealed worker and never reuse another engine's cache.
    reference = study.REFERENCE if study.TARGET.name in ('cloud-interaction-e815', 'cloud-frontier-e849') else REFERENCE
    registrations = study.REGISTRATIONS if study.TARGET.name == 'cloud-frontier-e849' else REGISTRATIONS
    require(tuple(p.name for p in payload[2:]) == study.WORKERS
            and control_reference(src, 'controls.py') == reference, 'Changed panel runner or controls')
    labels = (list(study.WORKLOADS) if independent else [name+'-0' for name in study.SEEDS])
    require(set(study.WORKLOADS) == {f'{name}-{i}' for name in study.SEEDS for i in (0, 1)},
            'Changed workload names')
    for label in labels:
        raw = subprocess.check_output(['bun', src/'bench/rust/policy_probe.ts', '--seed', label,
                                       '--rounds', str(study.ROUNDS), '--shards', '1', '--shard', '0'])
        rows = json.loads(raw)['rounds']
        require(digest(raw) == study.WORKLOADS[label] and len(rows) == study.ROUNDS
                and (independent or study.WORKLOADS[label] == study.WORKLOADS[label[:-1]+'1'])
                and all(r['seed'] == f'{label}/{i}/0' and r['games'] == len(r['pairs']) == 432
                        for i, r in enumerate(rows))
                and digest(json.dumps([r['pairs'] for r in rows], separators=(',', ':')).encode()) == registrations,
                'Changed deal streams or registrations')
    pins = dict(plan=fingerprint([plan, lanes, files]), launch=launch, reference=reference,
                files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size)
    require((pins['plan'], launch) == (study.PLAN, study.LAUNCH), study.TARGET.name+' pins '+str(pins))
    return pins


def build(check=False, *, study=None):
    if study is None:
        study = sys.modules[__name__]
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == p.absolute() for p in (study.TARGET, study.source.TARGET)),
            'Expected canonical game paths')
    if not check and os.path.lexists(study.TARGET):
        raise FileExistsError(study.TARGET)
    with tempfile.TemporaryDirectory(dir=study.TARGET.parent.resolve()) as temp:
        folder = Path(temp)/study.TARGET.name/'overlay'
        base, expected = study.overlay(folder)
        root = study.TARGET if check else Path(temp)/study.TARGET.name
        if not check:
            cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in study.jobs()], expected, folder/'bun')
            (root/'lanes.json').write_bytes(windows_json([[k] for k in study.SEEDS]))
            (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(root, base, expected, Path(temp)/'check', study)
        if not check:
            folder.rename(Path(temp)/'assembled')
            root.rename(study.TARGET)
        return pins


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check)))
