"""Build and verify isolated two-arm variants of the sealed E470 benchmark."""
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
import integrated_plan as base
import queue_integrated as trial
from queue_integrated import digest, require
from segment_plan import members, read_plan, windows_json


def verify(study, root, original, expected):
    config, groups, files = read_plan(root)
    specs, lanes = study.jobs()
    require(config == dict(original, inputs=config['inputs'], jobs=specs)
            and groups == lanes and files == expected
            and (root/'jobs.json').read_bytes() == windows_json(config)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'changed comparison inputs')
    members(root, config, files)
    pins = dict(plan=fingerprint([config, groups, files]), launch=dual_queue.plan(root)[1],
                inputs=config['inputs'], files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size)
    require((pins['plan'], pins['launch']) == (study.PLAN, study.LAUNCH), 'unexpected comparison pins '+str(pins))
    return pins


def build(study, check):
    target = study.TARGET
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (base.TARGET, target)),
            'expected local game/ and study folders')
    if not check and os.path.lexists(target):
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        root = Path(tmp)/target.name
        folder = root/'overlay'
        original, files = study.overlay(folder)
        if check:
            return verify(study, target, original, files)
        specs, groups = study.jobs()
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in specs], files, folder/'bun')
        (root/'lanes.json').write_bytes(windows_json(groups))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(study, root, original, files)
        folder.rename(Path(tmp)/'assembled')
        root.rename(target)
        return pins


def smoke(study, exe, check_report, prepare=None):
    target = study.TARGET
    pins = build(study, check=True)
    require(digest(base.read(exe)) == trial.WINDOWS, 'expected Windows E459')
    config, _, files = read_plan(target)
    results = []
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        members(target, config, files, overlay=Path(tmp))
        if prepare:
            prepare(Path(tmp))
        for slot, job in enumerate(config['jobs']):
            command = [sys.executable, '-IB', *job['args'], '--cpu-smoke', str(exe.absolute())]
            data = subprocess.check_output(command, cwd=tmp, env=dict(os.environ, CUDA_VISIBLE_DEVICES='-1'))
            result = check_report(slot, [json.loads(r) for r in data.splitlines()], cpu=True)
            require(not result['drift'], 'CPU reference and treatment diverged')
            results.append(result)
    return dict(pins=pins, devices=results)
