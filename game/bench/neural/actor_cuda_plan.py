"""E442. Assemble the isolated compact-9 ordered actor replay from E428.

From game/ run python -B bench/neural/actor_cuda_plan.py, then --check.
Only the two reports/*.log files are expected in the result archives.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import actor_cuda as trial
import cloud_queue
import dual_queue
from dual_report import require
from index_replicates import fingerprint
import ordered_curve_plan as prior
from segment_plan import members, read_plan, windows_json


SOURCE = prior.TARGET
TARGET = Path('.neural/cloud-actor-e442')
PREFIX = prior.PREFIX
BINARY = Path('.neural/linux-e436/trace7-sim')
CHECKPOINT = Path('.neural/pilot-e428-1/.neural/ppo-428-a/scratch.pt')
SCRIPTS = ('actor_cuda.py', 'actor_compact.py', 'actor_speed.py')
PLAN = 'bbb653c12f66a3230df5a410ce39cf6a964fe487687de8456feb4e23bbfdf73b'
LAUNCH = 'a53b01169323a3e141d4c159cc203ff3b27a1988d4fafca562ca785b19db0ac7'


def jobs():
    specs = [dict(name='actor-442-'+suffix, args=[PREFIX+'actor_cuda.py', '--slot', str(i)], outputs=[])
             for i, suffix in enumerate(('a', 'b'))]
    return specs, [[j['name']] for j in specs]


def read(path):
    require(path.resolve(strict=True) == path.absolute() and path.is_file(), 'Expected local actor input')
    return path.read_bytes()


def additions():
    for name in SCRIPTS:
        data = read(HERE/name).replace(b'\r\n', b'\n')
        compile(data, name, 'exec')
        yield PREFIX+name, data
    for name, pin in trial.PINS.items():
        path = CHECKPOINT if name == 'scratch.pt' else Path('.neural/replays-e421')/name
        data = read(path)
        require(sha256(data).hexdigest() == pin, 'Changed E398 actor input '+name)
        yield (trial.DATA/name).as_posix(), data
    binary = read(BINARY)
    require(sha256(binary).hexdigest() == trial.SIM, 'Unexpected E436 simulator')
    yield trial.EXE, binary


def expected(files):
    result = files.copy()
    require(result.pop(prior.EXE) == prior.SIM, 'Wrong E428 simulator')
    for name, pin in trial.PINS.items():
        result[(trial.DATA/name).as_posix()] = pin
    for name in SCRIPTS:
        result[PREFIX+name] = sha256(read(HERE/name).replace(b'\r\n', b'\n')).hexdigest()
    result[trial.EXE] = trial.SIM
    require(len(result) == len(files) + len(trial.PINS) + len(SCRIPTS), 'Overlapping input names')
    return result


def verify(root, base, manifest):
    plan, lanes, files = read_plan(root)
    specs, groups = jobs()
    require(plan == dict(base, inputs=plan['inputs'], jobs=specs) and groups == lanes and manifest == files
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed E442 inputs, simulator or device order')
    members(root, plan, files)
    pins = dict(plan=fingerprint([plan, lanes, files]), launch=dual_queue.plan(root)[1],
                inputs=plan['inputs'], files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size)
    require((pins['plan'], pins['launch']) == (PLAN, LAUNCH), 'Unexpected actor pins '+str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (SOURCE, TARGET)),
            'Expected game/ and local research packages')
    base, lanes, files = read_plan(SOURCE)
    require(fingerprint([base, lanes, files]) == prior.PLAN and dual_queue.plan(SOURCE)[1] == prior.LAUNCH,
            'Changed E428 source package')
    manifest = expected(files)
    if check:
        members(SOURCE, base, files)
        return verify(TARGET, base, manifest)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/TARGET.name
        overlay = root/'overlay'
        members(SOURCE, base, files, overlay=overlay, replace={prior.EXE})
        for name, data in additions():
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


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2, allow_nan=False))
