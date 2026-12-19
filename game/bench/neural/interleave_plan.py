"""Build E312 locally from the locked E310 archive. Neither job publishes a model.

From game/ run python -B bench/neural/interleave_plan.py, then repeat with --check.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
from index_replicates import fingerprint
from segment_plan import members, read_plan, windows_json

SOURCE = Path('.neural/cloud-referee-e310')
TARGET = Path('.neural/cloud-interleave-e312')
SOURCE_PLAN = 'f6c2224e67a7225499ace8e5b935957be04dbf397fb6a220df6334d9e87c73bc'
SOURCE_LAUNCH = '68dc3e871e1207f3be6e03da51b557ab238d9dbf5d4299cc614c1e5d1ad45837'
PREFIX = '.neural/actor-a-source/bench/neural/'
MODULE = PREFIX + 'native_interleave.py'
PHASE = PREFIX + 'phase_bench.py'
PHASE_SHA = '8e9ecb12b9b2599ba2967e9d2892c3e060bd37ba95ef5757ceae69cee3796ce6'
PLAN = 'a0af97e3856e2e750af569fd364650cd3ecc300b0f96aa9f2e70715f08129f25'
LAUNCH = 'bf61fa897a10f28c997d2d686ab84d5a045226b9409c6c500d73433925af8cd5'


def jobs():
    queue = [dict(name=f'interleave-a-{i}', args=[MODULE, '--order', order], outputs=[])
             for i, order in enumerate(('serial-first', 'overlap-first'))]
    return queue, [[j['name']] for j in queue]


def workers():
    scripts = {}
    for name in (MODULE, PHASE):
        path = HERE / Path(name).name
        if path.resolve(strict=True) != path or not path.is_file():
            raise ValueError('Expected regular E312 drivers')
        data = path.read_bytes().replace(b'\r\n', b'\n')
        compile(data, name, 'exec')
        scripts[name] = data
    if sha256(scripts[PHASE]).hexdigest() != PHASE_SHA:
        raise ValueError('Expected the frozen E309 phase driver')
    return scripts


def source():
    plan, lanes, manifest = read_plan(SOURCE)
    if (fingerprint([plan, lanes, manifest]) != SOURCE_PLAN or dual_queue.plan(SOURCE)[1] != SOURCE_LAUNCH
            or {MODULE, PHASE}.intersection(manifest)):
        raise ValueError('Unexpected E310 plan, launch or existing driver')
    return plan, manifest


def assemble(root, manifest, scripts):
    overlay = root / 'overlay'
    for name in (MODULE, PHASE):
        with (overlay / name).open('xb') as output:
            output.write(scripts[name])
    queue, lanes = jobs()
    cloud_queue.build(root, [dict(j, inputs=[MODULE, PHASE]) for j in queue], manifest, overlay / 'bun')
    (root / 'lanes.json').write_bytes(windows_json(lanes))
    (root / 'jobs.json').write_bytes(windows_json(read_plan(root)[0]))


def verify(root, original, manifest, scripts):
    plan, groups, files = read_plan(root)
    queue, lanes = jobs()
    worker = sha256(scripts[MODULE]).hexdigest()
    if (plan != dict(original, jobs=queue, inputs=plan['inputs']) or groups != lanes
            or files != manifest | {MODULE: worker, PHASE: PHASE_SHA}
            or (root / 'jobs.json').read_bytes() != windows_json(plan)
            or (root / 'lanes.json').read_bytes() != windows_json(groups)
            or (root / 'files.json').read_bytes() != json.dumps(files, sort_keys=True).encode()):
        raise ValueError('Changed E312 commands, lanes or input manifest')
    members(root, plan, files)
    result = dict(plan=fingerprint([plan, groups, files]), launch=dual_queue.plan(root)[1],
                  inputs=plan['inputs'], worker=worker, phase=PHASE_SHA, files=len(files),
                  bytes=(root / 'inputs.tar.gz').stat().st_size)
    if (result['plan'], result['launch']) != (PLAN, LAUNCH):
        raise ValueError('Unexpected E312 pins ' + json.dumps(result))
    return result


def build(check=False):
    if (Path.cwd() != HERE.parents[1] or SOURCE.resolve() != Path.cwd() / SOURCE
            or TARGET.resolve() != Path.cwd() / TARGET):
        raise ValueError('Run from game/ with checkout-local queues')
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    original, manifest = source()
    scripts = workers()
    if check:
        members(SOURCE, original, manifest)
        return verify(TARGET, original, manifest, scripts)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        work = Path(tmp) / TARGET.name
        overlay = work / 'overlay'
        members(SOURCE, original, manifest, overlay=overlay)
        assemble(work, manifest, scripts)
        result = verify(work, original, manifest, scripts)
        overlay.rename(Path(tmp) / 'assembled')
        work.rename(TARGET)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
