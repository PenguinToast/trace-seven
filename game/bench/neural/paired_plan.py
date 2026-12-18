"""Build the offline E280 pair from E243. Run from game/ with Python -B.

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
from bounded_replicates import FOCUS, PAIRED
from dual_report import digest, require
from index_replicates import fingerprint
from segment_plan import members, read_plan, windows_json


SOURCE = Path('.neural') / FOCUS.root
TARGET = Path('.neural') / PAIRED.root
PREFIX = '.neural/bounded-ab-source/bench/neural/'
PINS = {'native_trial.py': queue_paired.TRIAL, 'native.py': queue_paired.WORKER, **queue_paired.SCRIPTS}


def jobs(base):
    result = []
    for original, (name, seed), order in zip(base['jobs'], PAIRED.seeds.items(),
                                             ('control-first', 'joint-first'), strict=True):
        args = original['args'].copy()
        args[1] = '.neural/' + name
        i = args.index('--decision-critic-order')
        args[i:i+2] = ['--paired-actor-order', order]
        args.remove('--overlap-credit')
        for key, value in (('--seed', name), ('--deals', name + '-dev'),
                           ('--control-cache', args[1] + '-controls'), ('--training-seed', str(seed))):
            args[args.index(key) + 1] = value
        result.append(dict(name=name, args=args, outputs=[args[1], args[1] + '-controls']))
    return result, [[job['name']] for job in result]


def verify(root, base, manifest):
    plan, lanes, files = read_plan(root)
    pair, groups = jobs(base)
    require(plan == dict(base, jobs=pair, inputs=plan['inputs']) and lanes == groups
            and (root / 'jobs.json').read_bytes() == windows_json(plan)
            and (root / 'lanes.json').read_bytes() == windows_json(groups), 'Changed E280 jobs')
    require(files == manifest | {PREFIX + k: v for k, v in PINS.items()},
            'Changed E280 source or dependency')
    members(root, plan, files)
    _, signature, payload = dual_queue.plan(root)
    require(all(cloud_queue.harness_for(j) == 'queue_paired.py' for j in pair)
            and [p.name for p in payload[2:]] == ['queue_pack.py', 'queue_native.py', 'queue_catalogue.py',
                                                 'queue_paired.py', 'lanes.json', 'gpu_load.py'],
            'Mismatched paired actor recovery harness')
    plan_id = fingerprint([plan, lanes, files])
    require((plan_id, signature) == (PAIRED.manifest, PAIRED.launch), 'Changed frozen paired actor package or launcher')
    return dict(plan=plan_id, launch=signature, inputs=plan['inputs'],
                files=len(files), bytes=(root / 'inputs.tar.gz').stat().st_size)


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd() / SOURCE,
            'Run from game/ with the original Focus directory')
    base, lanes, manifest = read_plan(SOURCE)
    require(fingerprint([base, lanes, manifest]) == FOCUS.manifest
            and dual_queue.plan(SOURCE)[1] == FOCUS.launch, 'Expected the pinned E243 package')
    if check:
        members(SOURCE, base, manifest)
        return verify(TARGET, base, manifest)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp) / TARGET.name
        overlay = root / 'overlay'
        names = {PREFIX + name for name in PINS}
        require(names - set(manifest) == {PREFIX + 'paired_actor.py'}, 'Unexpected E280 overlay')
        members(SOURCE, base, manifest, overlay=overlay, replace=names)
        for name, pin in PINS.items():
            src = HERE / name
            require(src.resolve(strict=True) == src and src.is_file(),
                    'Expected a regular replacement ' + name)
            data = src.read_bytes().replace(b'\r\n', b'\n')
            require(digest(data) == pin, 'Changed paired actor implementation ' + name)
            with (overlay / PREFIX / name).open('xb') as out:
                out.write(data)
        pair, groups = jobs(base)
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in pair], set(manifest) | names, overlay / 'bun')
        (root / 'lanes.json').write_bytes(windows_json(groups))
        (root / 'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        result = verify(root, base, manifest)
        overlay.rename(Path(tmp) / 'assembled')
        root.rename(TARGET)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
