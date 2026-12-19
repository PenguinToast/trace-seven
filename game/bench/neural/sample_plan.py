"""Build E344 by replacing only the learning and study drivers in the pinned E322 package."""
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
from boost_plan import PREFIX, TREE
from bounded_replicates import BOOST, SAMPLE
from dual_report import digest, require
from index_replicates import fingerprint
from queue_sample import SCRIPTS
from segment_plan import control_reference, members, read_plan, windows_json


SOURCE = Path('.neural') / BOOST.root
TARGET = Path('.neural') / SAMPLE.root


def jobs(base):
    queue = []
    for parent, (name, seed), order in zip(base['jobs'], SAMPLE.seeds.items(),
                                            ('control-first', 'priority-first'), strict=True):
        args = parent['args'].copy()
        args[1] = '.neural/' + name
        i = args.index('--boost-order')
        args[i:i+2] = ['--sample-order', order]
        for flag, value in (('seed', name), ('deals', name+'-dev'), ('training-seed', str(seed)),
                            ('control-cache', args[1]+'-controls'), ('iterations', str(SAMPLE.rounds))):
            args[args.index('--' + flag)+1] = value
        queue.append(dict(name=name, args=args, outputs=[args[1], args[1]+'-controls']))
    return queue, [[j['name']] for j in queue]


def scripts():
    files = {}
    for name, pin in SCRIPTS.items():
        path = HERE / name
        require(path.resolve(strict=True) == path and path.is_file(), 'Unexpected study source')
        if name == 'native_trial.py':
            # E367 added an independent Runner horizon protocol.
            data = subprocess.check_output(['git', 'show', '4df156ec:game/bench/neural/native_trial.py'], cwd=HERE)
        elif name == 'native.py':
            # Freeze the original E344 worker before the Runner horizon option.
            data = subprocess.check_output(['git', 'show', 'e470c5cd:game/bench/neural/native.py'], cwd=HERE)
        else:
            data = path.read_bytes().replace(b'\r\n', b'\n')
        require(digest(data) == pin, 'Changed sampling module ' + name)
        compile(data, name, 'exec')
        files[PREFIX+name] = data
    return files


def prepare(root, check):
    base, groups, manifest = read_plan(SOURCE)
    require(fingerprint([base, groups, manifest]) == BOOST.manifest and dual_queue.plan(SOURCE)[1] == BOOST.launch,
            'Unexpected E322 base')
    queue, lanes = jobs(base)
    overlay = root / 'overlay'
    files = scripts()
    expected = manifest | {k: digest(v) for k, v in files.items()}
    if not check:
        members(SOURCE, base, manifest, overlay=overlay, replace=files.keys())
        for name, data in files.items():
            with (overlay / name).open('xb') as out:
                out.write(data)
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in queue], expected, overlay / 'bun')
        (root / 'lanes.json').write_bytes(windows_json(lanes))
        (root / 'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
    plan, assignments, actual = read_plan(root)
    require(plan == dict(base, jobs=queue, inputs=plan['inputs']) and assignments == lanes and actual == expected
            and (root / 'jobs.json').read_bytes() == windows_json(plan)
            and (root / 'lanes.json').read_bytes() == windows_json(lanes), 'Changed sample jobs or inputs')
    with tempfile.TemporaryDirectory(dir=root.parent) as tmp:
        members(root, plan, actual, overlay=Path(tmp))
        require(control_reference(Path(tmp) / TREE, 'controls.py') == SAMPLE.reference,
                'Changed control code or rules')
    _, launch, payload = dual_queue.plan(root)
    require([p.name for p in payload[2:]] == ['queue_pack.py', 'queue_native.py', 'queue_catalogue.py',
                                              'queue_sample.py', 'lanes.json', 'gpu_load.py'],
            'Changed recovery harness')
    key = fingerprint([plan, assignments, actual])
    result = dict(plan=key, launch=launch, inputs=plan['inputs'], files=len(actual),
                  bytes=(root / 'inputs.tar.gz').stat().st_size)
    require((key, launch) == (SAMPLE.manifest, SAMPLE.launch), 'Unexpected sampling plan ' + str(result))
    return result


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd() / SOURCE
            and TARGET.resolve() == Path.cwd() / TARGET, 'Run from game/ with checkout-local queues')
    if check:
        return prepare(TARGET, True)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent) as tmp:
        root = Path(tmp) / TARGET.name
        info = prepare(root, False)
        (root / 'overlay').rename(Path(tmp) / 'assembled')
        root.rename(TARGET)
        return info


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
