"""E631. Isolate the grouped PPO graph behind E606 on the existing dual worker."""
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
import queue_encoder_graph as worker
from segment_plan import members, read_plan
from stream_fixture import require
import union_plan as source

TARGET = Path('.neural/cloud-encoder-e631')
PREFIX = source.PREFIX
PLAN = '9b8dfb9c381400448b2dd0cafe28389ba2370933ee24d7d53d5d28d254b5b038'
LAUNCH = '34866a15fe861122a7574edff795a37ae4f1a9c79eed3704389d9e2bc2c39e2a'
# The live trainer continued to evolve after these E631 sources were sealed.
SCRIPTS = {
    'queue_encoder_graph.py': 'f37616b98f2828cca247de41ffe6a2f6c67ab9b47c9a3cf8d327fdb4284838c3',
    'encoder_pack.py': 'f13257cc6d4bfba423305e16b9a999842d7a25d8b25fcc2ef6ed5ffc3b581454',
    'encoder_graph.py': 'dfa4fae8c40b55e9763434f2160f041de6912a9d51c4737e49d09deb499122d5',
}


def jobs():
    specs = [dict(name='encoder-631-'+key, args=[PREFIX+'queue_encoder_graph.py', '--slot', str(i)],
                  outputs=[]) for i, key in enumerate('ab')]
    return specs, [[job['name']] for job in specs]


def _parent():
    config, groups, files = read_plan(source.TARGET)
    require(fingerprint([config, groups, files]) == source.PLAN
            and dual_queue.plan(source.TARGET)[1] == source.LAUNCH, 'Changed E606 package')
    return config, files


def overlay(folder):
    config, files = _parent()
    members(source.TARGET, config, files, overlay=folder, replace={worker.LIB.as_posix()})
    for name, pin in SCRIPTS.items():
        raw = read(HERE/name).replace(b'\r\n', b'\n')
        require(sha256(raw).hexdigest() == pin, 'Changed E631 source '+name)
        compile(raw, name, 'exec')
        with (folder/(PREFIX+name)).open('xb') as f:
            f.write(raw)
        files[PREFIX+name] = pin
    binary = read(Path('.neural/encoder-e627/linux-a')/worker.LIB.name)
    require(sha256(binary).hexdigest() == worker.LIB_SHA, 'Wrong Linux layout binary')
    with (folder/worker.LIB).open('xb') as out:
        out.write(binary)
    files[worker.LIB.as_posix()] = worker.LIB_SHA
    return config, files


def build(check=False):
    study = sys.modules[__name__]
    if not check:
        return integrated_fork.build(study, False)
    # Authenticate the original package in place. The same verifier as initial
    # assembly checks every member, manifest, job, lane, plan and launch hash.
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (source.TARGET, TARGET)),
            'Expected local game/ and study folders')
    config, files = _parent()
    members(source.TARGET, config, files)
    files.update({PREFIX+name: pin for name, pin in SCRIPTS.items()})
    files[worker.LIB.as_posix()] = worker.LIB_SHA
    return integrated_fork.verify(study, TARGET, config, files)


def smoke(exe, library):
    pins = build(True)
    config, _, files = read_plan(TARGET)
    results = {}
    with TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        members(TARGET, config, files, overlay=Path(tmp))
        for slot, job in enumerate(config['jobs']):
            cmd = [sys.executable, '-IB', *job['args'], '--cpu-smoke', str(exe.resolve(strict=True)),
                   '--library', str(library.resolve(strict=True))]
            row = json.loads(subprocess.check_output(cmd, cwd=tmp))
            trial = row['trial']
            tag = 'ab'[slot]+'0'
            marker = worker.fixture.tape(worker.fixture.ARCHIVE, tag)[2]
            count = marker['log'][-1]['ordered_ppo']['observations']
            dense, grouped = trial['results']
            require(row['slot'] == slot and row['end'] > row['start'] and trial['tag'] == tag
                    and trial['gpu'] is False and trial['library'] == worker.WIN_LIB
                    and trial['simulator'] == worker.WINDOWS
                    and trial['input'] == dict(verified_rows=count, synthetic_deals=list(range(6)))
                    and [r['size'] for r in trial['results']] == [0, 1]
                    and dense['projected'] == dense['dense'] > grouped['projected'] > 0
                    and grouped['max_parameter_error'] < 1e-5, 'Invalid CPU rehearsal')
            results[tag] = dict(verified_rows=count, rows=dense['coverage']['observations'],
                                projected=[dense['dense'], grouped['projected']],
                                error=grouped['max_parameter_error'])
    return dict(pins=pins, tapes=results)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--cpu-smoke', type=Path, nargs=2, metavar=('EXE', 'LIBRARY'))
    args = parser.parse_args()
    print(json.dumps(smoke(*args.cpu_smoke) if args.cpu_smoke else build(args.check), allow_nan=False))
