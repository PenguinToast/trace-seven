"""Freeze the two opposite-order E304 timings locally from the E253 archive.

From game/ run python -B bench/neural/phase_plan.py, then repeat with --check.
Both jobs are disposable. Only the benchmark driver is new in the payload.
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

SOURCE = Path('.neural/cloud-recent-e253')
TARGET = Path('.neural/cloud-phase-e304')
MODULE = '.neural/recent-source/bench/neural/phase_bench.py'
PLAN = '4d1cd1b5411991083e4e837e9035cf6adca8123ec2da4bf85ddbab042341bad3'
LAUNCH = '87bc238137c07436194268dae4eac4f59b4ba4ca01b79b3c182b212df87c4052'


def jobs():
    queue = [dict(name=f'phase-a-{i}', args=[MODULE, '--order', order], outputs=[])
             for i, order in enumerate(('serial-first', 'overlap-first'))]
    return queue, [[j['name']] for j in queue]


def worker():
    path = HERE / 'phase_bench.py'
    if path.resolve(strict=True) != path or not path.is_file():
        raise ValueError('Expected a regular driver')
    data = path.read_bytes().replace(b'\r\n', b'\n')
    compile(data, MODULE, 'exec')
    return data


def assemble(root, manifest, data):
    overlay = root / 'overlay'
    with (overlay / MODULE).open('xb') as output:
        output.write(data)
    queue, lanes = jobs()
    cloud_queue.build(root, [dict(j, inputs=[MODULE]) for j in queue], manifest, overlay / 'bun')
    (root / 'lanes.json').write_bytes(windows_json(lanes))
    (root / 'jobs.json').write_bytes(windows_json(read_plan(root)[0]))


def verify(root, original, manifest, data):
    plan, groups, files = read_plan(root)
    queue, lanes = jobs()
    digest = sha256(data).hexdigest()
    if (plan != dict(original, jobs=queue, inputs=plan['inputs']) or groups != lanes
            or MODULE in manifest or files != manifest | {MODULE: digest}
            or (root / 'jobs.json').read_bytes() != windows_json(plan)
            or (root / 'lanes.json').read_bytes() != windows_json(groups)
            or (root / 'files.json').read_bytes() != json.dumps(files, sort_keys=True).encode()):
        raise ValueError('Changed E304 commands, lanes or input manifest')
    members(root, plan, files)
    result = dict(plan=fingerprint([plan, groups, files]), launch=dual_queue.plan(root)[1],
                  inputs=plan['inputs'], worker=digest, files=len(files),
                  bytes=(root / 'inputs.tar.gz').stat().st_size)
    if (result['plan'], result['launch']) != (PLAN, LAUNCH):
        raise ValueError('Unexpected E304 pins ' + json.dumps(result))
    return result


def build(check=False):
    from turn_plan import OLD, PREFIX, identities

    if (Path.cwd() != HERE.parents[1] or SOURCE.resolve() != Path.cwd() / SOURCE
            or TARGET.resolve() != Path.cwd() / TARGET):
        raise ValueError('Run from game/ with checkout-local queues')
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    base, lanes, manifest = read_plan(SOURCE)
    if (fingerprint([base, lanes, manifest]) != OLD.manifest or dual_queue.plan(SOURCE)[1] != OLD.launch
            or MODULE in manifest):
        raise ValueError('Unexpected E253 plan, launch or existing driver')
    data = worker()
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        work = Path(tmp) / TARGET.name
        overlay = work / 'overlay'
        members(SOURCE, base, manifest, overlay=overlay)
        if identities(overlay / PREFIX) != (OLD.reference, OLD.source):
            raise ValueError('Unexpected E253 trainer or reference')
        if not check:
            assemble(work, manifest, data)
        result = verify(TARGET if check else work, base, manifest, data)
        if not check:
            overlay.rename(Path(tmp) / 'assembled')
            work.rename(TARGET)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
