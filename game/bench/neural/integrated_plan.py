"""Assemble E470 under game/ using only checked E428, E442 and E459 sources.

Run integrated_plan.py first, then --check. Use --cpu-smoke E459_EXE from
a Torch interpreter with the local Bun, board and frame pack libraries.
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
from index_replicates import fingerprint
import ordered_actor as actor
import ordered_curve_plan as prior
import ordered_submit as submit
from projection_cuda_plan import ARCHIVE, BINARY, read
import queue_integrated as trial
from queue_integrated import digest, require
from segment_plan import members, read_plan, windows_json


SOURCE = prior.TARGET
TARGET = Path('.neural/cloud-integrated-e470')
ANCHOR = Path('.neural/parent-e470/scratch.pt')
PREFIX = prior.PREFIX
PLAN = '4a46a84180493d175df5358325b754e8527ee31f63155770e0d86714f687281d'
LAUNCH = '889b170e012f9d42f3d77e98f84ce1234c989b450b86ac49070a1fae961cdb12'
EXTRA = ('ordered_submit.py', 'ordered_actor.py', 'actor_compact.py', 'actor_speed.py',
         'queue_duplex.py', 'queue_catalogue.py', 'queue_native.py', 'duplex_worker.py',
         'integrated_evidence.py', 'queue_integrated.py')


def jobs():
    specs = [dict(name='integrated-470-'+suffix, args=[PREFIX+'queue_integrated.py', '--slot', str(i)],
                  outputs=[]) for i, suffix in enumerate(('a', 'b'))]
    return specs, [[j['name']] for j in specs]


def tape(device, lane, i):
    path = ARCHIVE/('ab'[device]+str(lane)+f'-{i:04d}')
    raw = read(path.with_suffix('.json'))
    marker = json.loads(read(path.with_suffix('.ready.json')))
    ident = marker['identity']
    require(ident['initial'] == trial.PARENT and digest(raw) == marker['files']['.json']
            and ident['args'][ident['args'].index('--seed')+1] == str(trial.SEEDS[device][lane]),
            'changed E428 anchor, seed or tape')
    return raw, marker


def schedule(device, lane):
    rounds = []
    for i in range(4):
        raw, _ = tape(device, lane, i)
        data = json.loads(raw)
        require(data['games'] == len(data['pairs']) == 432 and data['parallel'] == 384, 'incomplete rotation')
        rounds.append({k: data[k] for k in ('seed', 'games', 'parallel', 'pairs')})
    return trial.workload(json.dumps(dict(rounds=rounds)).encode(), device, lane, False)


def assemble(src):
    extra = {trial.EXE.as_posix(): read(BINARY), (trial.DATA/'scratch.pt').as_posix(): read(ANCHOR)}
    require(list(map(digest, extra.values())) == [trial.SIM, trial.PARENT], 'wrong simulator or anchor')
    for d in range(2):
        for lane in range(2):
            extra[(trial.DATA/f'{d}-{lane}.json').as_posix()] = schedule(d, lane)
    for name in EXTRA:
        data = read(HERE/name).replace(b'\r\n', b'\n')
        compile(data, name, 'exec')
        extra[PREFIX+name] = data
    require(not src.keys() & extra.keys(), 'new file collides with E428')
    # The referee, deck lists, game rules and transfer stay fixed. The benchmark
    # has no use for the historical opponent or the original full-size policies.
    remove = {prior.EXE, *(k for k in src if k.endswith('.pt'))}
    require(src[prior.EXE] == prior.SIM and len(remove) == 4, 'unexpected E428 executable or parents')
    expected = {k: v for k, v in src.items() if k not in remove} | {k: digest(v) for k, v in extra.items()}
    require(all(expected[PREFIX+k] == sha for k, sha in actor.DEPENDENCIES.items()),
            'changed ordered actor dependency')
    return remove, extra, expected


def overlay(folder):
    base, groups, src = read_plan(SOURCE)
    require(fingerprint([base, groups, src]) == prior.PLAN and dual_queue.plan(SOURCE)[1] == prior.LAUNCH,
            'unverified E428 package')
    remove, extra, expected = assemble(src)
    members(SOURCE, base, src, overlay=folder, replace=remove)
    for name, body in extra.items():
        p = folder/name
        p.parent.mkdir(exist_ok=True, parents=True)
        with p.open('xb') as out:
            out.write(body)
    for name in sorted(set(submit.ORIGINAL) | set(actor.ORIGINAL)):
        key = PREFIX+name
        data = read(folder/key)
        if name in submit.ORIGINAL:
            data = submit.inject(name, data)
        if name in actor.ORIGINAL:
            data = actor.inject(name, data)
        expected[key] = digest(data)
        (folder/key).write_bytes(data)
    return base, expected


def verify(root, base, expected):
    plan, lanes, files = read_plan(root)
    specs, groups = jobs()
    require(plan == dict(base, inputs=plan['inputs'], jobs=specs) and groups == lanes and expected == files
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'changed E470 jobs, scripts or training inputs')
    members(root, plan, files)
    pins = dict(plan=fingerprint([plan, lanes, files]), launch=dual_queue.plan(root)[1],
                inputs=plan['inputs'], files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size)
    require((pins['plan'], pins['launch']) == (PLAN, LAUNCH), 'unexpected E470 pins '+str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (SOURCE, TARGET)),
            'expected local game/ and study folders')
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/TARGET.name
        folder = root/'overlay'
        base, files = overlay(folder)
        if check:
            return verify(TARGET, base, files)
        specs, groups = jobs()
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in specs], files, folder/'bun')
        (root/'lanes.json').write_bytes(windows_json(groups))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(root, base, files)
        folder.rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return pins


def smoke(exe):
    from integrated_results import verify as verify_report
    pins = build(check=True)
    require(digest(read(exe)) == trial.WINDOWS, 'expected Windows E459')
    plan, _, files = read_plan(TARGET)
    results = []
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        members(TARGET, plan, files, overlay=Path(tmp))
        for slot, job in enumerate(plan['jobs']):
            command = [sys.executable, '-IB', *job['args'], '--cpu-smoke', str(exe.absolute())]
            data = subprocess.check_output(command, cwd=tmp, env=dict(os.environ, CUDA_VISIBLE_DEVICES='-1'))
            results.append(verify_report(slot, [json.loads(r) for r in data.splitlines()], cpu=True))
    return dict(pins=pins, devices=results)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument('--check', action='store_true')
    group.add_argument('--cpu-smoke', type=Path, metavar='WINDOWS_EXE')
    args = parser.parse_args()
    print(json.dumps(smoke(args.cpu_smoke) if args.cpu_smoke else build(args.check), allow_nan=False))
