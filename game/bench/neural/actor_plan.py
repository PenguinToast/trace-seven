"""Assemble E268 once from E217 plus the accepted native-c2 transcripts.

From game/ run python -B bench/neural/actor_plan.py [--check]. Offline only.
E217 used these same schedules and weights to sample new moves. Here we replay
the original accepted moves, including three recovered games in round one.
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
import index_replicates as index
from replay_plan import PREFIX, SOURCE
from segment_plan import members, read_plan, windows_json

TARGET = Path('.neural/cloud-actor-e268')
PLAN = 'dfe05c1ed1b28c3b605e0c3a9ba5613b090b6fd37e2829cef5e0fef85d511293'
LAUNCH = '8aadaac7ee9faa65536ca4535a3126aaa64bcc85591d4a02b111ded36650f389'
SCRIPT = PREFIX + 'actor_compact.py'
TRANSCRIPTS = {
    '0000.choices.json': '4df15d2246d70403deab8ca5126935739e977d1f3ec216a6eb2953ef6cf122d5',
    '0000.audit.json': 'c1e1cbc1b31ea17181ea098aaeb5620cbe1efaad19f9f4ac1df086bc418cfbe2',
    '0001.choices.json': '01d68060ad6957006aa7d41c53804463495268f7341646dac4bfa083f32e5c5b',
    '0001.audit.json': '2f66b6a5eacb6596d9b4a2ce277ba7f293feb0834016d08ea4420d5d6443a9df',
}


def jobs():
    result = []
    for i in (0, 1):
        checkpoint = index.SOURCE + ('/0000.pt' if i else '.pt')
        args = [SCRIPT, f'{index.SOURCE}/{i:04d}.json', '--exe', '.neural/progress-e116b',
                '--checkpoint', checkpoint, '--device', 'cuda', '--repeat', '2']
        if i:
            args.append('--reverse')
        result.append(dict(name=f'compact-a-{i}', args=args, outputs=[]))
    return result, [[j['name']] for j in result]


def verify(root):
    """Use only pinned packaged bytes on reread. No dependency on current trainer files."""
    spec, lanes, manifest = read_plan(root)
    if (root.name != TARGET.name or index.fingerprint([spec, lanes, manifest]) != PLAN
            or (spec['jobs'], lanes) != jobs() or dual_queue.plan(root)[1] != LAUNCH):
        raise ValueError('Changed actor plan, sources, device assignment or payload')
    members(root, spec, manifest)
    return dict(plan=PLAN, launch=LAUNCH, inputs=spec['inputs'], files=len(manifest),
                bytes=(root/'inputs.tar.gz').stat().st_size)


def assemble(root):
    base, lanes, manifest = read_plan(SOURCE)
    if ((index.fingerprint([base, lanes, manifest]), dual_queue.plan(SOURCE)[1])
            != index.STUDIES[SOURCE.name]):
        raise ValueError('Changed E217 source')
    overlay = root / 'overlay'
    members(SOURCE, base, manifest, overlay=overlay)
    extra = {}
    for name, expected in TRANSCRIPTS.items():
        key = index.SOURCE + '/' + name
        path = Path(key)
        if path.resolve(strict=True) != Path.cwd()/path or not path.is_file():
            raise ValueError('Expected a regular local transcript')
        extra[key] = path.read_bytes()
        if sha256(extra[key]).hexdigest() != expected:
            raise ValueError('Changed transcript ' + name)
    script = HERE / 'actor_compact.py'
    if script.resolve(strict=True) != script or not script.is_file():
        raise ValueError('Expected a regular benchmark module')
    extra[SCRIPT] = script.read_bytes().replace(b'\r\n', b'\n')
    for path, data in extra.items():
        with (overlay/path).open('xb') as f:
            f.write(data)
    pair, groups = jobs()
    cloud_queue.build(root, [dict(j, inputs=[SCRIPT]) for j in pair],
                      manifest.keys() | extra.keys(), overlay / 'bun')
    (root/'lanes.json').write_bytes(windows_json(groups))
    (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
    if read_plan(root)[2] != manifest | {k: sha256(v).hexdigest() for k,v in extra.items()}:
        raise ValueError('Changed frozen files')


def build(check=False):
    if Path.cwd() != HERE.parents[1] or TARGET.parent.resolve() != Path.cwd()/TARGET.parent:
        raise ValueError('Run from game/ with the local .neural directory')
    if check:
        return verify(TARGET)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp) / TARGET.name
        assemble(root)
        result = verify(root)
        (root/'overlay').rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
