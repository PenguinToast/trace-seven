"""E372 replay. Match full-coverage serialized and overlapped learning on E348 inputs.

Build both plans from game/ with python -B bench/neural/cycle_plan.py.
Use --check for read-only validation. Each job retains its original
workload name and slot. The two launch hashes isolate recovery namespaces.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dual_queue
from dual_report import require
import duplex_plan as original
from index_replicates import fingerprint
from segment_plan import read_plan, windows_json

SOURCE = original.TARGET
TARGETS = tuple(Path('.neural') / ('cloud-cycle-e372'+suffix) for suffix in ('a', 'b'))
PLANS = ('56f3a3b0949e9fe8fcf317869677ff03a8c0b51b1ae552750ec64cd43de5dbb3', '2c8b4daf9260d37fa4f61ec10e0a8d8c3cc19507d4565c61bcba5bcf3a3a77df')
LAUNCHES = ('8cedfc0381f785013e0498db9a7707c08f90d645e9fd4ce7c4defc744e9bfe01', 'f918a155b79e888a8f4e2156451f1921ad0a0016c49da22bd9f8e14231940001')
MODES = (('serial', 'overlap'), ('overlap', 'serial'))


def jobs(index, source):
    require(type(index) is int and index in (0, 1), 'Expected schedule index 0 or 1')
    result = []
    for name, mode, spec in zip(original.SEEDS, MODES[index], source, strict=True):
        args = spec['args']
        require(spec['name'] == name and args[1:3] == ['.neural/'+name, '--duplex']
                and spec['outputs'] == [args[1]], 'Unexpected source assignment')
        result.append(dict(spec, args=[*args[:3], '--cycle', mode, *args[3:]]))
    return result


def prepare(index, root, check):
    original.build(check=True)
    base, lanes, files = read_plan(SOURCE)
    plan = dict(base, jobs=jobs(index, base['jobs']))
    if not check:
        root.mkdir()
        for name in ('files.json', 'inputs.tar.gz', 'lanes.json'):
            shutil.copyfile(SOURCE/name, root/name)
        (root/'jobs.json').write_bytes(windows_json(plan))
    key = fingerprint([plan, lanes, files])
    require(read_plan(root) == [plan, lanes, files] and key == PLANS[index]
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes),
            'Unexpected E372 manifest '+key)
    _, launch, payload = dual_queue.plan(root)
    require([p.name for p in payload[2:]] == ['queue_pack.py', 'queue_native.py', 'queue_catalogue.py',
                                             'queue_duplex.py', 'duplex_worker.py', 'queue_cycle.py',
                                             'lanes.json', 'gpu_load.py'], 'Unexpected scheduling harness')
    require(launch == LAUNCHES[index] and launch != original.LAUNCH,
            'Unexpected E372 launch '+launch)
    return dict(plan=key, launch=launch, inputs=plan['inputs'], modes=MODES[index])


def build(index, check=False):
    require(type(index) is int and index in (0, 1), 'Expected schedule index 0 or 1')
    target = TARGETS[index]
    require(Path.cwd() == HERE.parents[1] and target.resolve() == Path.cwd()/target
            and SOURCE.resolve() == Path.cwd()/SOURCE, 'Run from game/ with local research inputs')
    if check:
        return prepare(index, target, True)
    if os.path.lexists(target):
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent) as tmp:
        root = Path(tmp)/target.name
        result = prepare(index, root, False)
        root.rename(target)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    print(json.dumps([build(i, args.check) for i in range(2)], indent=2))
