"""Build or check the E276 replay-only overlay on the pinned E268 inputs."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import actor_plan
import cloud_queue
import dual_queue
from index_replicates import fingerprint
from replay_plan import PREFIX
from segment_plan import members, read_plan, windows_json


TARGET = Path('.neural/cloud-slots-e276')
PLAN = '4aa0a638601569c10eef60f398fe3f28f36989c708482a85a9dd48f5fad8d46e'
LAUNCH = '0205d363c74550aac436e8100d3b7c6c3a623cf7da495c91539a21ca1cd7d6a5'


def jobs():
    result = []
    original, _ = actor_plan.jobs()
    for i, item in enumerate(original):
        args = item['args']
        if args[6:10] != ['--device', 'cuda', '--repeat', '2']:
            raise ValueError('Unexpected E268 arguments')
        result.append(dict(name=f'slots-a-{i}', outputs=[],
                           args=[PREFIX+'slots_worker.py', *args[1:6], *args[10:]]))
    return result, [[j['name']] for j in result]


def verify(root):
    spec, lanes, manifest = read_plan(root)
    if (root.name != TARGET.name or fingerprint([spec, lanes, manifest]) != PLAN
            or (spec['jobs'], lanes) != jobs() or dual_queue.plan(root)[1] != LAUNCH):
        raise ValueError('Changed E276 inputs, launcher or device assignment')
    members(root, spec, manifest)
    return dict(plan=PLAN, launch=LAUNCH, inputs=spec['inputs'], files=len(manifest),
                bytes=(root/'inputs.tar.gz').stat().st_size)


def assemble(root):
    source = actor_plan.TARGET
    actor_plan.verify(source)
    base, _, manifest = read_plan(source)
    overlay = root/'overlay'
    members(source, base, manifest, overlay=overlay)
    for script in ('actor_slots.py', 'slots_worker.py'):
        path = HERE/script
        if path.resolve(strict=True) != path or not path.is_file():
            raise ValueError('Expected a regular benchmark module')
        data = path.read_bytes().replace(b'\r\n', b'\n')
        with (overlay/PREFIX/script).open('xb') as out:
            out.write(data)
        manifest[PREFIX+script] = sha256(data).hexdigest()
    pair, lanes = jobs()
    cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in pair], manifest, overlay/'bun')
    (root/'lanes.json').write_bytes(windows_json(lanes))
    (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
    if read_plan(root)[2] != manifest:
        raise ValueError('Unexpected change to packaged files')


def build(check=False):
    if Path.cwd() != HERE.parents[1] or TARGET.parent.resolve() != Path.cwd()/TARGET.parent:
        raise ValueError('Run from game/ using the local .neural directory')
    if check:
        return verify(TARGET)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    TARGET.mkdir()
    with tempfile.TemporaryDirectory(dir=TARGET.resolve()) as tmp:
        stage = Path(tmp)/TARGET.name
        assemble(stage)
        result = verify(stage)
        for name in ('inputs.tar.gz', 'files.json', 'lanes.json', 'jobs.json'):
            (stage/name).rename(TARGET/name)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
