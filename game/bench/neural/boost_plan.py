"""Package a two-seed compact learning-rate comparison from the verified E286 source."""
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
from bounded_replicates import BOOST, PAIRED_286
from dual_report import digest, require
from index_replicates import fingerprint
from queue_boost import SCRIPTS
from segment_plan import control_reference, members, read_plan, windows_json


SOURCE = Path('.neural') / PAIRED_286.root
TARGET = Path('.neural') / BOOST.root
PREFIX = '.neural/bounded-ab-source/bench/neural/'
SIM = Path('.neural/linux-e320/trace7-sim')
SIM_SHA = '0449ecddb7bad7d537b58ed43b6718003db99f3cf8a4b771148a0c005d03e479'
TREE = PREFIX.removesuffix('bench/neural/')
# E310's alternate pair with their production filenames and original tensor import.
VERIFIER = {
    TREE+'engine/match.ts': '67026192376699b83c866f6382eeadabf0d8f82a0927739ded648d4ac61f3434',
    TREE+'bench/rust/audit.ts': '9c77710b0c9b3f5d45626e5e0d13bc3cccf4529cf108a9cbd8278461687e3b56',
    TREE+'bench/rust/tensor.ts': '27d2389f2e716744fc789c2a130f924eab10a5c2d54b728cf48fe2ebe506553a',
}
PINS = {PREFIX+k: v for k, v in SCRIPTS.items()} | {BOOST.exe: SIM_SHA} | VERIFIER


def jobs(base):
    pair = []
    for original, (name, seed), order in zip(base['jobs'], BOOST.seeds.items(),
                                             ('control-first', 'boost-first'), strict=True):
        args = original['args'].copy()
        args[1] = '.neural/' + name
        index = args.index('--paired-actor-order')
        args[index:index+2] = ['--boost-order', order]
        for field, value in (('seed', name), ('deals', name+'-dev'), ('control-cache', args[1]+'-controls'),
                             ('training-seed', str(seed)), ('iterations', str(BOOST.rounds)), ('exe', BOOST.exe)):
            args[args.index('--'+field)+1] = value
        args.append('--overlap-credit')
        pair.append(dict(name=name, args=args, outputs=[args[1], args[1]+'-controls']))
    return pair, [[j['name']] for j in pair]


def assemble(root, overlay, base, manifest):
    members(SOURCE, base, manifest, overlay=overlay, replace=set(PINS) | {PAIRED_286.exe})
    for name, pin in PINS.items():
        if name in VERIFIER or name in (PREFIX + 'native.py', PREFIX + 'native_trial.py'):
            # E322 predates the optional registration transport. Recreate
            # its original reader even after the local trainer advances.
            rev = 'd817edb2' if name in VERIFIER else '8815c05f'
            path = name.removeprefix(TREE)
            raw = subprocess.check_output(['git', 'show', rev+':game/'+path], cwd=HERE)
        else:
            src = SIM if name == BOOST.exe else HERE / Path(name).name
            require(src.resolve(strict=True) == src.absolute() and src.is_file(), 'Unexpected conversion source')
            raw = src.read_bytes()
            if name != BOOST.exe:
                raw = raw.replace(b'\r\n', b'\n')
        require(digest(raw) == pin, 'Changed conversion source ' + name)
        with (overlay / name).open('xb') as dst:
            dst.write(raw)
    pair, groups = jobs(base)
    cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in pair],
                      (manifest.keys() - {PAIRED_286.exe}) | PINS.keys(), overlay / 'bun')
    (root / 'lanes.json').write_bytes(windows_json(groups))
    (root / 'jobs.json').write_bytes(windows_json(read_plan(root)[0]))


def verify(root, base, manifest):
    plan, groups, files = read_plan(root)
    pair, lanes = jobs(base)
    expected = manifest | PINS
    del expected[PAIRED_286.exe]
    require(plan == dict(base, jobs=pair, inputs=plan['inputs']) and groups == lanes and files == expected
            and (root / 'jobs.json').read_bytes() == windows_json(plan)
            and (root / 'lanes.json').read_bytes() == windows_json(groups), 'Changed conversion pair')
    with tempfile.TemporaryDirectory(dir=root.parent) as tmp:
        members(root, plan, files, overlay=Path(tmp))
        require(control_reference(Path(tmp) / TREE, 'controls.py') == BOOST.reference,
                'Changed development controls')
    _, launch, payload = dual_queue.plan(root)
    require([p.name for p in payload[2:]] == ['queue_pack.py', 'queue_native.py', 'queue_catalogue.py',
                                              'queue_boost.py', 'lanes.json', 'gpu_load.py'],
            'Changed conversion recovery harness')
    key = fingerprint([plan, groups, files])
    require((key, launch) == (BOOST.manifest, BOOST.launch), 'Unexpected conversion plan or launcher')
    return dict(plan=key, launch=launch, inputs=plan['inputs'], files=len(files),
                bytes=(root / 'inputs.tar.gz').stat().st_size)


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd()/SOURCE
            and TARGET.resolve() == Path.cwd()/TARGET, 'Expected the original project input directories')
    base, lanes, manifest = read_plan(SOURCE)
    require(fingerprint([base, lanes, manifest]) == PAIRED_286.manifest
            and dual_queue.plan(SOURCE)[1] == PAIRED_286.launch, 'Changed E286 source')
    if check:
        members(SOURCE, base, manifest)
        return verify(TARGET, base, manifest)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp) / TARGET.name
        overlay = root / 'overlay'
        assemble(root, overlay, base, manifest)
        overlay.rename(Path(tmp) / 'assembled')
        result = verify(root, base, manifest)
        root.rename(TARGET)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
