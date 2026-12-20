"""E593. Carry the frozen E578 inputs into the paired E591 readout trial."""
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
from integrated_plan import read
import queue_readout as worker
from segment_plan import members, read_plan
import stream_fixture as fixture
from stream_fixture import require
import streams_plan as source

TARGET = Path('.neural/cloud-readout-e593')
PREFIX = source.PREFIX
PLAN = '1d7215580046433a0a42676bf4023f00c549e56d5755b83752eefee01f41b635'
LAUNCH = '17d6d231c74700561d323eb26e6418ddf31b2e3ea4d32b76a741aa2059b43868'
SCRIPTS = ('queue_readout.py', 'readout_trial.py', 'actor_readout.py')


def jobs():
    specs = [dict(name='readout-593-'+key, args=[PREFIX+'queue_readout.py', '--slot', str(i)],
                  outputs=[]) for i, key in enumerate('ab')]
    return specs, [[job['name']] for job in specs]


def overlay(folder):
    config, groups, files = read_plan(source.TARGET)
    require(fingerprint([config, groups, files]) == source.PLAN
            and dual_queue.plan(source.TARGET)[1] == source.LAUNCH, 'Changed E578 package')
    keep = {k: v for k, v in files.items() if not k.startswith(PREFIX)
            or k in (PREFIX+'queue_streams.py', PREFIX+'stream_fixture.py')}
    members(source.TARGET, config, files, overlay=folder, replace=files.keys()-keep.keys())
    require(keep[worker.EXE.as_posix()] == worker.SIM and keep[fixture.WEIGHTS] == fixture.PARENT,
            'Wrong simulator or actor')
    with TemporaryDirectory() as tmp:
        tree = Path(tmp)/'tree'
        worker.compact(folder, tree)
        fixture.stage(tree, Path(tmp)/'checked')
    for name in SCRIPTS:
        raw = read(HERE/name).replace(b'\r\n', b'\n')
        compile(raw, name, 'exec')
        with (folder/(PREFIX+name)).open('xb') as f:
            f.write(raw)
        keep[PREFIX+name] = sha256(raw).hexdigest()
    return config, keep


def build(check=False):
    return integrated_fork.build(sys.modules[__name__], check)


def smoke(exe):
    pins = build(True)
    config, _, files = read_plan(TARGET)
    reports = {}
    with TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        members(TARGET, config, files, overlay=Path(tmp))
        for slot, job in enumerate(config['jobs']):
            cmd = [sys.executable, '-IB', *job['args'], '--cpu-smoke', str(exe.resolve(strict=True))]
            rows = subprocess.check_output(cmd, cwd=tmp).splitlines()
            for tag, line in zip(worker.tags(slot), rows, strict=True):
                row = json.loads(line)
                trial = row['trial']
                _, _, marker = fixture.tape(Path(tmp)/Path(fixture.WEIGHTS).parent, tag)
                audit = trial['proof']['audit']
                require(row['slot'] == slot and row['end'] > row['start']
                        and trial['tag'] == tag and trial['gpu'] is False and trial['ratio'] is None
                        and trial['frames'] == 4 and len(trial['seconds']) == 2
                        and trial['simulator'] == worker.WINDOWS and trial['coverage']['packed'] > 0
                        and audit['complete'] == 432 and not audit['recovered']
                        and audit['rows'] == marker['log'][-1]['ordered_ppo']['observations'],
                        'Incomplete readout rehearsal')
                reports[tag] = dict(rows=audit['rows'], coverage=trial['coverage'], evidence=trial['evidence'])
    return dict(pins=pins, tapes=reports)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--cpu-smoke', type=Path)
    args = p.parse_args()
    print(json.dumps(smoke(args.cpu_smoke) if args.cpu_smoke else build(args.check), allow_nan=False))
