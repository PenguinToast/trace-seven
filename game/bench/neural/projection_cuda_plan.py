"""Assemble E464 from the frozen E428 Python tree, E459 ELF and E456 tapes.

From game/ run python -IB bench/neural/projection_cuda_plan.py then --check.
Use --cpu-smoke WINDOWS_EXE with a Torch Python to rehearse both archived jobs.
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
from dual_report import require
from index_replicates import fingerprint
import ordered_curve_plan as prior
import projection_cuda as trial
from segment_plan import members, read_plan, windows_json


SOURCE = prior.TARGET
TARGET = Path('.neural/cloud-projection-e464')
PREFIX = prior.PREFIX
BINARY = Path('.neural/linux-e459/trace7-sim')
ARCHIVE = Path('.neural/replay-e453c')
PLAN = '8439bf95200ae89c97e580b063a208b66bd650fc8353576cc4a876d661086315'
LAUNCH = 'f99a7766ff227812b47f89aea87e3dd005f8d5a2c18a70041b0a105768703e1e'


def jobs():
    specs = [dict(name='projection-464-'+suffix, args=[PREFIX+'queue_projection.py', '--slot', str(i)],
                  outputs=[]) for i, suffix in enumerate(('a', 'b'))]
    return specs, [[j['name']] for j in specs]


def read(path):
    require(path.resolve(strict=True) == path.absolute() and path.is_file(), 'Expected local projection input')
    return path.read_bytes()


def additions():
    for name in ('queue_projection.py', 'projection_cuda.py', 'sparse_projection.py'):
        data = read(HERE/name).replace(b'\r\n', b'\n')
        compile(data, name, 'exec')
        yield PREFIX+name, data
    for label in (*trial.TAPES, trial.FALLBACK, trial.PREVIOUS):
        marker = read(ARCHIVE/(label+'.ready.json'))
        yield (trial.DATA/(label+'.ready.json')).as_posix(), marker
        if label != trial.PREVIOUS:
            for suffix in ('.json', '.choices.json', '.audit.json'):
                data = read(ARCHIVE/(label+suffix))
                require(sha256(data).hexdigest() == json.loads(marker)['files'][suffix],
                        'Changed E428 training receipt')
                yield (trial.DATA/(label+suffix)).as_posix(), data
    binary = read(BINARY)
    require(sha256(binary).hexdigest() == trial.SIM, 'Unexpected E459 simulator')
    yield trial.EXE, binary


def verify(root, base, expected):
    plan, lanes, files = read_plan(root)
    specs, groups = jobs()
    require(plan == dict(base, inputs=plan['inputs'], jobs=specs) and groups == lanes and expected == files
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed E464 inputs or device order')
    members(root, plan, files)
    pins = dict(plan=fingerprint([plan, lanes, files]), launch=dual_queue.plan(root)[1],
                inputs=plan['inputs'], files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size)
    require((pins['plan'], pins['launch']) == (PLAN, LAUNCH), 'Unexpected projection pins '+str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (SOURCE, TARGET)),
            'Expected game/ and local research packages')
    base, lanes, files = read_plan(SOURCE)
    require(fingerprint([base, lanes, files]) == prior.PLAN and dual_queue.plan(SOURCE)[1] == prior.LAUNCH,
            'Changed E428 source package')
    keep = {k: v for k, v in files.items() if k == 'bun' or k.startswith(PREFIX) and k.endswith('.py')}
    extra = dict(additions())
    require(keep.keys().isdisjoint(extra), 'Overlapping worker inputs')
    manifest = keep | {k: sha256(data).hexdigest() for k, data in extra.items()}
    if check:
        members(SOURCE, base, files)
        return verify(TARGET, base, manifest)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/TARGET.name
        overlay = root/'overlay'
        members(SOURCE, base, files, overlay=overlay, replace=files.keys()-keep.keys())
        for name, data in extra.items():
            out = overlay/name
            out.parent.mkdir(parents=True, exist_ok=True)
            with out.open('xb') as f:
                f.write(data)
        specs, groups = jobs()
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in specs], manifest, overlay/'bun')
        (root/'lanes.json').write_bytes(windows_json(groups))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(root, base, manifest)
        overlay.rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return pins


def smoke(exe):
    from projection_cuda_results import WINDOWS, verify as verify_report
    pins = build(check=True)
    require(sha256(read(exe)).hexdigest() == WINDOWS, 'Expected Windows E459')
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
    result = smoke(args.cpu_smoke) if args.cpu_smoke else build(args.check)
    print(json.dumps(result, indent=2, allow_nan=False))
