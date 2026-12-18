"""Build the offline E280 or E284 pair from E243. Run from game/ with Python -B.

Use --check to verify an existing folder. No training or remote access.
"""
import argparse
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
import queue_paired
from bounded_replicates import FOCUS, PAIRED, PAIRED_FIXED
from dual_report import digest, require
from index_replicates import fingerprint
from segment_plan import members, read_plan, windows_json


SOURCE = Path('.neural') / FOCUS.root
TARGET = Path('.neural') / PAIRED.root
LINUX = Path('.neural/linux-e283/trace7-sim')
RELEASE = '17e05338512b2fdfaa153dab556f92b89502e161d12f7ec6bae88d0950a396bd'
PREFIX = '.neural/bounded-ab-source/bench/neural/'
PINS = {'native_trial.py': queue_paired.TRIAL, 'native.py': queue_paired.WORKER, **queue_paired.SCRIPTS}


def jobs(base, protocol=PAIRED):
    result = []
    for original, (name, seed), order in zip(base['jobs'], protocol.seeds.items(),
                                             ('control-first', 'joint-first'), strict=True):
        args = original['args'].copy()
        args[1] = '.neural/' + name
        i = args.index('--decision-critic-order')
        args[i:i+2] = ['--paired-actor-order', order]
        args.remove('--overlap-credit')
        args[args.index('--exe')+1] = protocol.exe
        for key, value in (('--seed', name), ('--deals', name + '-dev'),
                           ('--control-cache', args[1] + '-controls'), ('--training-seed', str(seed))):
            args[args.index(key) + 1] = value
        result.append(dict(name=name, args=args, outputs=[args[1], args[1] + '-controls']))
    return result, [[job['name']] for job in result]


def verify(root, base, manifest, protocol=PAIRED):
    plan, lanes, files = read_plan(root)
    pair, groups = jobs(base, protocol)
    require(plan == dict(base, jobs=pair, inputs=plan['inputs']) and lanes == groups
            and (root / 'jobs.json').read_bytes() == windows_json(plan)
            and (root / 'lanes.json').read_bytes() == windows_json(groups), 'Changed paired actor jobs')
    expected = manifest | {PREFIX + k: v for k, v in PINS.items()}
    if protocol == PAIRED_FIXED:
        expected.pop(FOCUS.exe)
        expected[protocol.exe] = RELEASE
    require(files == expected, 'Changed paired actor source or dependency')
    members(root, plan, files)
    _, signature, payload = dual_queue.plan(root)
    require(all(cloud_queue.harness_for(j) == 'queue_paired.py' for j in pair)
            and [p.name for p in payload[2:]] == ['queue_pack.py', 'queue_native.py', 'queue_catalogue.py',
                                                 'queue_paired.py', 'lanes.json', 'gpu_load.py'],
            'Mismatched paired actor recovery harness')
    plan_id = fingerprint([plan, lanes, files])
    require((plan_id, signature) == (protocol.manifest, protocol.launch), 'Changed frozen paired actor package or launcher')
    return dict(plan=plan_id, launch=signature, inputs=plan['inputs'],
                files=len(files), bytes=(root / 'inputs.tar.gz').stat().st_size)


def build(check=False, *, updated=False):
    protocol = PAIRED_FIXED if updated else PAIRED
    target = Path('.neural') / protocol.root
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd() / SOURCE,
            'Run from game/ with the original Focus directory')
    base, lanes, manifest = read_plan(SOURCE)
    require(fingerprint([base, lanes, manifest]) == FOCUS.manifest
            and dual_queue.plan(SOURCE)[1] == FOCUS.launch, 'Expected the pinned E243 package')
    if check:
        members(SOURCE, base, manifest)
        return verify(target, base, manifest, protocol)
    if os.path.lexists(target):
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        root = Path(tmp) / target.name
        overlay = root / 'overlay'
        names = {PREFIX + name for name in PINS}
        require(names - set(manifest) == {PREFIX + 'paired_actor.py'}, 'Unexpected E280 overlay')
        inputs = set(manifest) | names
        if updated:
            names.add(FOCUS.exe)
            inputs.remove(FOCUS.exe)
            inputs.add(protocol.exe)
        members(SOURCE, base, manifest, overlay=overlay, replace=names)
        if updated:
            require(LINUX.resolve(strict=True) == Path.cwd() / LINUX, 'Expected local E283 release')
            binary = LINUX.read_bytes()
            require(digest(binary) == RELEASE, 'Changed Linux simulator')
            with (overlay / protocol.exe).open('xb') as out:
                out.write(binary)
        for name, pin in PINS.items():
            src = HERE / name
            require(src.resolve(strict=True) == src and src.is_file(),
                    'Expected a regular replacement ' + name)
            data = src.read_bytes().replace(b'\r\n', b'\n')
            require(digest(data) == pin, 'Changed paired actor implementation ' + name)
            with (overlay / PREFIX / name).open('xb') as out:
                out.write(data)
        pair, groups = jobs(base, protocol)
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in pair], inputs, overlay / 'bun')
        (root / 'lanes.json').write_bytes(windows_json(groups))
        (root / 'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        result = verify(root, base, manifest, protocol)
        overlay.rename(Path(tmp) / 'assembled')
        root.rename(target)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    parser.add_argument('--updated', action='store_true', help='Use the corrected E283 release in both arms')
    args = parser.parse_args()
    print(json.dumps(build(args.check, updated=args.updated), indent=2))
