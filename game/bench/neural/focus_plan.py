"""Build the offline E243 pair from E209. Run from game/ with Python -B.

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
from bounded_replicates import BOUNDED, FOCUS
from dual_report import digest, require
from index_replicates import fingerprint
from segment_plan import members, read_plan, windows_json


SOURCE = Path('.neural') / BOUNDED.root
TARGET = Path('.neural') / FOCUS.root
PREFIX = '.neural/bounded-ab-source/bench/neural/'
PINS = {
    'native_trial.py': '62358ca428bc27c3520a660e126010288efedc0e4fab854cfa23003bc8c79748',
    'native.py': 'a4097e997c6cc69d67b662d741f8675e335fd94e4bd9fbe29500c65b66f378fb',
    'learning.py': '5ba35f2ea62a2df12c2483e0421a6f95385e27755a16804f559e65b6de9c05b9',
    'resident.py': 'a606fa0e47dd59c9bb86ec3665ae72feaf50f4d3ece66213976f65a2b43fc9d9',
}


def jobs(base):
    result = []
    for original, (name, seed), order in zip(base['jobs'], FOCUS.seeds.items(),
                                             ('control-first', 'focused-first'), strict=True):
        args = original['args'].copy()
        args[1] = '.neural/' + name
        i = args.index('--bounded-order')
        args[i:i+2] = ['--decision-critic-order', order]
        for key, value in (('--seed', name), ('--deals', name + '-dev'),
                           ('--control-cache', args[1] + '-controls'), ('--training-seed', str(seed))):
            args[args.index(key) + 1] = value
        result.append(dict(name=name, args=args, outputs=[args[1], args[1] + '-controls']))
    return result, [[job['name']] for job in result]


def verify(root, base, manifest):
    import queue_focus
    plan, lanes, files = read_plan(root)
    pair, groups = jobs(base)
    require(plan == dict(base, jobs=pair, inputs=plan['inputs']) and lanes == groups
            and (root / 'jobs.json').read_bytes() == windows_json(plan)
            and (root / 'lanes.json').read_bytes() == windows_json(groups), 'Changed E243 jobs')
    require(files.keys() == manifest.keys() and files == manifest | {PREFIX + k: v for k, v in PINS.items()},
            'Changed E243 source or dependency')
    members(root, plan, files)
    _, signature, payload = dual_queue.plan(root)
    require((queue_focus.TRIAL, queue_focus.WORKER) == (PINS['native_trial.py'], PINS['native.py'])
            and all(cloud_queue.harness_for(j) == 'queue_focus.py' for j in pair)
            and [p.name for p in payload[2:]] == ['queue_pack.py', 'queue_native.py', 'queue_catalogue.py',
                                                 'queue_focus.py', 'lanes.json', 'gpu_load.py'],
            'Mismatched Focus recovery harness')
    plan_id = fingerprint([plan, lanes, files])
    require((plan_id, signature) == (FOCUS.manifest, FOCUS.launch), 'Changed frozen Focus package or launcher')
    return dict(plan=plan_id, launch=signature, inputs=plan['inputs'],
                files=len(files), bytes=(root / 'inputs.tar.gz').stat().st_size)


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd() / SOURCE,
            'Run from game/ with the original Bounded directory')
    base, lanes, manifest = read_plan(SOURCE)
    require(fingerprint([base, lanes, manifest]) == BOUNDED.manifest
            and dual_queue.plan(SOURCE)[1] == BOUNDED.launch, 'Expected the pinned E209 package')
    if check:
        members(SOURCE, base, manifest)
        return verify(TARGET, base, manifest)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp) / TARGET.name
        overlay = root / 'overlay'
        members(SOURCE, base, manifest, overlay=overlay, replace={PREFIX + name for name in PINS})
        for name, pin in PINS.items():
            src = HERE / name
            require(src.resolve(strict=True) == src and src.is_file() and PREFIX + name in manifest,
                    'Expected a regular replacement ' + name)
            data = src.read_bytes().replace(b'\r\n', b'\n')
            require(digest(data) == pin, 'Changed Focus implementation ' + name)
            with (overlay / PREFIX / name).open('xb') as out:
                out.write(data)
        pair, groups = jobs(base)
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in pair], manifest, overlay / 'bun')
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
