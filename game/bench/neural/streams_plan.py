"""Package the E573 scheduling comparison only after checking its frozen inputs."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dual_queue
from index_replicates import fingerprint
import integrated_fork
import integrated_plan as base
import queue_streams as worker
from segment_plan import members, read_plan
import stream_fixture as fixture
from stream_fixture import require

TARGET = Path('.neural/cloud-streams-e578')
PREFIX = '.neural/streams-source/bench/neural/'
PLAN = '85ef01e5ab0d2e793a806f979684308f4498c8c29463d61ca6ecb16b2f4e87ce'
LAUNCH = '7073ece0a8dfc6ce7e3f5fe964d45698ef642ca7fefe5607751a04571b992ca9'
SCRIPTS = ('queue_streams.py', 'stream_fixture.py', 'stream_trial.py', 'stream_actor.py',
           'join_probe.py', 'join_learner.py', 'sparse_projection.py')


def jobs():
    specs = [dict(name='streams-578-'+key, args=[PREFIX+'queue_streams.py', '--slot', str(i)],
                  outputs=[]) for i, key in enumerate('ab')]
    return specs, [[job['name']] for job in specs]


def overlay(folder):
    original, groups, files = read_plan(base.TARGET)
    require(fingerprint([original, groups, files]) == base.PLAN
            and original['inputs'] == fixture.INPUTS and dual_queue.plan(base.TARGET)[1] == base.LAUNCH,
            'Unverified E470 inputs')
    fixed = {'bun', worker.EXE.as_posix(), fixture.WEIGHTS, fixture.SOURCE+'data/cards.json'}
    keep = {k: v for k, v in files.items() if k in fixed or
            (k.startswith(fixture.SOURCE+'bench/neural/') and k.endswith('.py'))}
    require(keep[worker.EXE.as_posix()] == worker.SIM and keep[fixture.WEIGHTS] == fixture.PARENT,
            'Wrong E459 simulator or parent')
    members(base.TARGET, original, files, overlay=folder, replace=files.keys()-keep.keys())
    data = folder/Path(fixture.WEIGHTS).parent
    for tag in fixture.PINS:
        fixture.tape(fixture.ARCHIVE, tag, data)
    for path in data.glob('*.json'):
        keep[path.relative_to(folder).as_posix()] = sha256(path.read_bytes()).hexdigest()
    # Confirm the same 153 input files the deployed child will see.
    with TemporaryDirectory() as tmp:
        tree = Path(tmp)/'tree'
        worker.compact(folder, tree)
        fixture.stage(tree, Path(tmp)/'verified')
    (folder/PREFIX).mkdir(parents=True)
    for name in SCRIPTS:
        raw = base.read(HERE/name).replace(b'\r\n', b'\n')
        compile(raw, name, 'exec')
        with (folder/(PREFIX+name)).open('xb') as f:
            f.write(raw)
        keep[PREFIX+name] = sha256(raw).hexdigest()
    return original, keep


def build(check=False):
    return integrated_fork.build(sys.modules[__name__], check)


def smoke(exe):
    pins = build(True)
    config, groups, files = read_plan(TARGET)
    with TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        members(TARGET, config, files, overlay=Path(tmp))
        # Both slots use one identical fixture in CPU mode. Run it once.
        cmd = [sys.executable, '-IB', *config['jobs'][0]['args'], '--cpu-smoke', str(exe.resolve(strict=True))]
        row = json.loads(subprocess.check_output(cmd, cwd=tmp))
        result = row['trial']
        verify = result['repeat']
        require(row['slot'] == 0 and row['end'] > row['start'] and result['cpu_only'] is True
                and result['input'] == dict(verified_rows=170384, synthetic_deals=list(range(6)))
                and all(t['steps'] == 2544 and t['choices'] == 2266 for t in verify['ppo'])
                and verify['stores_sha256'] == '3d9945900becdce0ef8d7be0cb777a6e4bb74db483269f1dbed2cf40a84d2504',
                'Changed CPU replay or training fixture')
        return dict(pins=pins, check=verify['stores_sha256'], **result['input'])


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--cpu-smoke', type=Path)
    args = p.parse_args()
    print(json.dumps(smoke(args.cpu_smoke) if args.cpu_smoke else build(args.check), allow_nan=False))
