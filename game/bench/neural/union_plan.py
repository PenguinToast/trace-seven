"""E606. Package the masked cross-read timing comparison behind E599."""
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
import queue_union as worker
from segment_plan import members, read_plan
from stream_fixture import require
import streams_plan as source

TARGET = Path('.neural/cloud-union-e606')
PREFIX = source.PREFIX
PLAN = 'fd4522e2a78b52b32d6fe7bcfe005ef9435561861b6d3918cda7bc17073fd160'
LAUNCH = '5178cbce6ef5cdfcaf1cd8cd798bd07cc174358b8b60476dd3f1b7e9d28ce8a5'
SCRIPTS = ('queue_union.py', 'union_trial.py', 'union_reads.py', 'union_pack.py')


def jobs():
    specs = [dict(name='union-606-'+key, args=[PREFIX+'queue_union.py', '--slot', str(i)],
                  outputs=[]) for i, key in enumerate('ab')]
    return specs, [[job['name']] for job in specs]


def overlay(folder):
    config, groups, files = read_plan(source.TARGET)
    require(fingerprint([config, groups, files]) == source.PLAN
            and dual_queue.plan(source.TARGET)[1] == source.LAUNCH, 'Changed E578 package')
    members(source.TARGET, config, files, overlay=folder)
    for name in SCRIPTS:
        raw = read(HERE/name).replace(b'\r\n', b'\n')
        compile(raw, name, 'exec')
        with (folder/(PREFIX+name)).open('xb') as f:
            f.write(raw)
        files[PREFIX+name] = sha256(raw).hexdigest()
    binary = read(Path('.neural/union-e604/linux-a')/worker.LIB.name)
    require(sha256(binary).hexdigest() == worker.LIB_SHA, 'Wrong Linux layout binary')
    with (folder/worker.LIB).open('xb') as out:
        out.write(binary)
    files[worker.LIB.as_posix()] = worker.LIB_SHA
    return config, files


def build(check=False):
    return integrated_fork.build(sys.modules[__name__], check)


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
            dense, eight, sixteen = trial['results']
            require(row['slot'] == slot and row['end'] > row['start'] and trial['tag'] == tag
                    and trial['gpu'] is False and trial['library'] == worker.WIN_LIB
                    and trial['simulator'] == worker.WINDOWS
                    and trial['input'] == dict(verified_rows=count, synthetic_deals=list(range(6)))
                    and [r['size'] for r in trial['results']] == [0, 8, 16]
                    and dense['projected'] == dense['dense'] > eight['projected'] > sixteen['projected'] > 0
                    and all(r['coverage'] == dense['coverage'] and r['checks'] == dense['checks']
                            and r['shuffle'] == dense['shuffle'] and r['dense'] == dense['dense']
                            and r['max_parameter_error'] < 1e-5 for r in trial['results']),
                    'Invalid CPU rehearsal')
            results[tag] = dict(verified_rows=count, rows=dense['coverage']['observations'],
                                stores=[r['stores_sha256'] for r in trial['results']],
                                projected=[r['projected'] for r in trial['results']],
                                error=[r['max_parameter_error'] for r in trial['results']])
    return dict(pins=pins, tapes=results)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--cpu-smoke', type=Path, nargs=2, metavar=('EXE', 'LIBRARY'))
    args = parser.parse_args()
    print(json.dumps(smoke(*args.cpu_smoke) if args.cpu_smoke else build(args.check), allow_nan=False))
