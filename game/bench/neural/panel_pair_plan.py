"""E379. Compare serial and overlapping panels on the unchanged E367 package.

From game/ run python -B bench/neural/panel_pair_plan.py to build the plan,
then repeat with --check to verify it without writing anything.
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
from horizon_inputs import REFERENCES, SCRATCH, PAST
from horizon_spec import HORIZON
from index_replicates import fingerprint
from segment_plan import members, read_plan, windows_json

SOURCE = Path('.neural') / HORIZON.root
TARGET = Path('.neural/cloud-panel-e379')
PLAN = 'db5f21b1ce10389eb2958f653fd0c305f47768703dca6f3f21898041896e3f70'
LAUNCH = '490cfcae3a82ce1e0a4c8ca1f1fa12689363a46ed4cfd2981fabcacf822cf6a0'
ORDERS = {'panel-a': 'serial-first', 'panel-b': 'overlap-first'}
WORKERS = ('queue_pack.py', 'queue_native.py', 'queue_panel_pair.py', 'panel_overlap_clock.py',
           'panel_pair_proof.py', 'queue_catalogue.py', 'queue_duplex.py', 'duplex_worker.py',
           'queue_horizon.py', 'lanes.json', 'gpu_load.py')


def jobs(source):
    result = []
    for old, spec, (name, order) in zip(HORIZON.seeds, source, ORDERS.items(), strict=True):
        args = spec['args']
        require(spec['name'] == old and args[0].endswith('/native_trial.py') and args[1] == '.neural/'+old
                and spec['outputs'] == [args[1], args[1]+'-controls'], 'Unexpected E367 assignment')
        directory = '.neural/'+name
        cmd = [args[0], directory, '--panel-pair', order]
        for flag, expected in (('--scratch', REFERENCES[SCRATCH]), ('--past', REFERENCES[PAST]),
                               ('--exe', HORIZON.exe)):
            require(args.count(flag) == 1 and args[-1] != flag and args[args.index(flag)+1] == expected,
                    'Unexpected E367 reference for '+flag)
            cmd.extend((flag, expected))
        result.append(dict(name=name, args=cmd, outputs=[directory, directory+'-controls']))
    return result


def prepare(root, check):
    base, groups, files = read_plan(SOURCE)
    require(fingerprint([base, groups, files]) == HORIZON.manifest
            and dual_queue.plan(SOURCE)[1] == HORIZON.launch, 'Changed E367 source')
    plan, lanes = dict(base, jobs=jobs(base['jobs'])), [[name] for name in ORDERS]
    key = fingerprint([plan, lanes, files])
    require(key == PLAN, 'Unexpected E379 manifest '+key)
    if not check:
        root.mkdir()
        for name in ('files.json', 'inputs.tar.gz'):
            shutil.copyfile(SOURCE/name, root/name)
        (root/'jobs.json').write_bytes(windows_json(plan))
        (root/'lanes.json').write_bytes(windows_json(lanes))
    require(read_plan(root) == [plan, lanes, files]
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed E379 assignments or inputs')
    members(root, plan, files)
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == WORKERS, 'Unexpected E379 scheduling harness')
    require(launch == LAUNCH and launch != HORIZON.launch, 'Unexpected E379 launch '+launch)
    return dict(plan=key, launch=launch, inputs=plan['inputs'], files=len(files), orders=ORDERS)


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd()/SOURCE
            and TARGET.resolve() == Path.cwd()/TARGET, 'Run from game/ with local research inputs')
    if check:
        return prepare(TARGET, True)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent) as tmp:
        root = Path(tmp)/TARGET.name
        result = prepare(root, False)
        root.rename(TARGET)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
