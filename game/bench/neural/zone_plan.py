"""Assemble an inert E274 replay from the E217 inputs plus two LF modules.

From game/ run python -B bench/neural/zone_plan.py [--check].
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
import index_replicates as index
from replay_plan import PREFIX, SOURCE
from segment_plan import members, read_plan, windows_json

TARGET = Path('.neural/cloud-zone-e274')
PLAN = 'c0e83f5317a1455e647508cb8e38144840b568f02edaeb9bac7dd8ff585d9e9b'
LAUNCH = 'd52733cbcdeb12dd5c6eabf2ce9e30cfc4f608bd6dce173de33bf42e12e1d188'
SCRIPT = PREFIX + 'zone_bench.py'


def jobs():
    pair = []
    for slot in (0, 1):
        args = [SCRIPT, index.SOURCE, '--exe', '.neural/progress-e116b', '--iteration', str(slot),
                '--device', 'cuda', '--runtime', 'bun', '--audit-workers', '12', '--repeat', '2']
        if slot:
            args.append('--reverse')
        pair.append(dict(name=f'zone-a-{slot}', args=args, outputs=[]))
    return pair, [[job['name']] for job in pair]


def verify(root):
    plan, lanes, files = read_plan(root)
    if (root.name != TARGET.name or index.fingerprint([plan, lanes, files]) != PLAN
            or (plan['jobs'], lanes) != jobs() or dual_queue.plan(root)[1] != LAUNCH):
        raise ValueError('Unrecognized E274 inputs, protocol or lane assignment')
    members(root, plan, files)
    return dict(plan=PLAN, launch=LAUNCH, inputs=plan['inputs'], files=len(files),
                bytes=(root / 'inputs.tar.gz').stat().st_size)


def assemble(root):
    base, lanes, manifest = read_plan(SOURCE)
    if (index.fingerprint([base, lanes, manifest]), dual_queue.plan(SOURCE)[1]) != index.STUDIES[SOURCE.name]:
        raise ValueError('Changed E217 source')
    overlay = root / 'overlay'
    members(SOURCE, base, manifest, overlay=overlay)
    expected = manifest.copy()
    for name in ('zone_bench.py', 'zone_catalogue.py'):
        path = HERE / name
        if path.resolve(strict=True) != path or not path.is_file() or PREFIX + name in manifest:
            raise ValueError('Expected a new regular benchmark module')
        data = path.read_bytes().replace(b'\r\n', b'\n')
        with (overlay / PREFIX / name).open('xb') as out:
            out.write(data)
        expected[PREFIX + name] = sha256(data).hexdigest()
    pair, lanes = jobs()
    cloud_queue.build(root, [dict(j, inputs=[SCRIPT]) for j in pair], expected, overlay / 'bun')
    (root / 'lanes.json').write_bytes(windows_json(lanes))
    plan, _, files = read_plan(root)
    if files != expected or plan != dict(base, inputs=plan['inputs'], jobs=pair):
        raise ValueError('Unexpected changes to frozen replay')
    (root / 'jobs.json').write_bytes(windows_json(plan))


def build(check=False):
    if Path.cwd() != HERE.parents[1] or TARGET.parent.resolve() != Path.cwd()/TARGET.parent:
        raise ValueError('Run from game/ with the local .neural directory')
    if not check:
        TARGET.mkdir()
        with tempfile.TemporaryDirectory(dir=TARGET.resolve()) as tmp:
            root = Path(tmp) / TARGET.name
            assemble(root)
            verify(root)
            for name in ('inputs.tar.gz', 'files.json', 'lanes.json', 'jobs.json'):
                (root / name).rename(TARGET / name)
    return verify(TARGET)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
