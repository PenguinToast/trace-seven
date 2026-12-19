"""E413. Freeze two orders of E402's exact run-history comparison.

From game/ with Bun 1.4.4 in PATH, run python -B bench/neural/structured_plan.py
to assemble locally, or --check to revalidate without changing either plan.
"""
import argparse
from dataclasses import dataclass
import io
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
from dual_report import digest, require
from horizon_inputs import ORIGINS, PAST, SCRATCH
from horizon_plan import EVAL, PREFIX, TREE
from horizon_spec import HORIZON, HORIZON_REGISTRATIONS
from index_replicates import fingerprint
from queue_structured import SCRIPTS
from segment_plan import control_reference, members, read_plan, windows_json

SOURCE = Path('.neural') / HORIZON.root
TARGET = Path('.neural/cloud-structured-e413')
BINARY = Path('.neural/linux-e411/trace7-sim')
EXE = '.neural/progress-e411'
SIM = '0b0c200a8aed7609e5ce0a5da3fe3ed910e7b0ead990e1fecdf8e26c79429177'
COMMIT = 'a559bf530a7fd548bbd8fd356ec631e54f1ff749'
SEEDS = {'runs-402-a': 569, 'runs-402-b': 571}
ORDERS = ('structured-first', 'current-first')
ROUNDS = 16
WORKLOADS = {
    'runs-402-a': '9b665ec852d309ab336496b8259345c8de09aa83e2e4c46f1c0bb95a63f537c8',
    'runs-402-b': 'b5aace4eefe0bcff941b1b86a82a6d90169451f3e9eb92920aeef11bcd8b074a',
}
REGISTRATIONS = HORIZON_REGISTRATIONS
REFERENCE = 'd89255385d88e54069ef0acc86aa7708af2838f32979ad32c45119a77aa7d11f'
PLAN = 'bb25bcfe009f02181ce0f0c1675bc24b161958b64266c49a0cf80630f0ca67d6'
LAUNCH = '891c9a8f278ba72cf24758ce6de8d03beb5878828858797c2806b368bb844057'


@dataclass(frozen=True)
class Release:
    target: Path
    binary: Path
    exe: str
    simulator: str
    manifest: str
    launch: str


ORIGINAL = Release(TARGET, BINARY, EXE, SIM, PLAN, LAUNCH)


def jobs(source, release=ORIGINAL):
    result = []
    for spec, (name, seed), order in zip(source, SEEDS.items(), ORDERS, strict=True):
        root = '.neural/' + name
        args = spec['args'].copy()
        require(args[2] == '--horizon-order' and args[4] == '--current-links'
                and args[args.index('--iterations')+1] == str(ROUNDS), 'Unexpected E367 arguments')
        args[1:5] = [root, '--run-order', order]
        for flag, value in (('exe', release.exe), ('seed', name), ('deals', 'runs-402-dev-' + name[-1]),
                            ('training-seed', str(seed)), ('control-cache', root+'-controls')):
            args[args.index('--'+flag)+1] = value
        result.append(dict(name=name, args=args, outputs=[root, root+'-controls']))
    return result


def sources(files):
    # E367's source allowlist and the compact title table imported by captions.ts.
    paths = sorted({k.removeprefix(TREE) for k in files if k.startswith(TREE)} | {'bench/rust/compact_titles.json'})
    query = ''.join(f'{COMMIT}:game/{p}\n' for p in paths)
    stream = io.BytesIO(subprocess.check_output(['git', 'cat-file', '--batch'], cwd=HERE, input=query.encode()))
    scripts = {}
    for path in paths:
        _, kind, size = stream.readline().split()
        require(kind == b'blob', 'Expected pinned regular source')
        scripts[TREE+path] = stream.read(int(size))
        require(stream.read(1) == b'\n', 'Missing Git object boundary')
    require(not stream.read() and all(digest(scripts[PREFIX+k]) == v for k, v in SCRIPTS.items()),
            'Unexpected E413 sources')
    return scripts


def schedules(tree):
    def run(module, *args):
        return subprocess.check_output(['bun', '--no-env-file', '--no-install', str(tree/module), *args])

    base = json.loads(run('bench/neural/sim.ts', 'schema', '2'))
    cards = set(base['cardIds'])
    require(len(cards) == 613 and base['encoder'] == 'a00f4fce899a9c4e336bfe57ac31a0ac1f0113bb19271949da79613b5275ff9e',
            'Unexpected encoder or print pool')
    for seed in SEEDS:
        raw = run('bench/rust/policy_probe.ts', '--seed', seed, '--rounds', str(ROUNDS), '--shards', '1', '--shard', '0')
        rounds = json.loads(raw)['rounds']
        ordered = json.dumps([r['pairs'] for r in rounds], separators=(',', ':')).encode()
        require(digest(raw) == WORKLOADS[seed] and len(rounds) == ROUNDS and digest(ordered) == REGISTRATIONS,
                'Changed assignments for ' + seed)
        for i, r in enumerate(rounds):
            prints = {x for pair in r['pairs'] for deck in pair for x in (deck['identity'], *deck['cards'])}
            require(r['games'] == len(r['pairs']) == 432 and r['seed'] == f'{seed}/{i}/0' and prints == cards,
                    'Missing print or changed round')


def verify(root, base, expected, tree, release=ORIGINAL):
    plan, groups, actual = read_plan(root)
    queue = jobs(base['jobs'], release)
    require(plan == dict(base, inputs=plan['inputs'], jobs=queue)
            and groups == [[j['name']] for j in queue] and actual == expected
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(actual, sort_keys=True).encode(),
            'Unexpected E413 files or assignments')
    members(root, plan, actual, overlay=tree)
    reference = control_reference(tree/TREE, 'controls.py')
    schedules(tree/TREE)
    _, launch, payload = dual_queue.plan(root)
    require([p.name for p in payload[2:]] == ['queue_pack.py', 'queue_native.py', 'queue_catalogue.py',
                                              'queue_structured.py', 'lanes.json', 'gpu_load.py'],
            'Changed recovery harness')
    key = fingerprint([plan, groups, actual])
    result = dict(plan=key, launch=launch, inputs=plan['inputs'], files=len(actual), reference=reference,
                  simulator=release.simulator)
    require((key, launch, reference) == (release.manifest, release.launch, REFERENCE), 'Unexpected pins '+str(result))
    return result


def build(check=False, *, release=ORIGINAL):
    target = release.target
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == p.absolute() for p in (SOURCE, target, release.binary)),
            'Expected local plans from game/')
    base, groups, files = read_plan(SOURCE)
    require(fingerprint([base, groups, files]) == HORIZON.manifest and dual_queue.plan(SOURCE)[1] == HORIZON.launch
            and {k: v for k, v in files.items() if not k.startswith(TREE)}
            == {'bun': files['bun'], HORIZON.exe: files[HORIZON.exe], SCRATCH: ORIGINS[SCRATCH], **EVAL},
            'Changed E367 source or parents')
    scripts = sources(files)
    expected = {k: digest(v) for k, v in scripts.items()} | ORIGINS | EVAL | {
        'bun': files['bun'], release.exe: release.simulator}
    if not check and os.path.lexists(target):
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        if check:
            return verify(target, base, expected, Path(tmp), release)
        root = Path(tmp)/target.name
        overlay = root/'overlay'
        members(SOURCE, base, files, overlay=overlay, replace={HORIZON.exe, *scripts})
        # transfer_runs verifies *both* neutral evaluation copies from the
        # originals. Only the teacher-free Scratch parameters enter training.
        require(Path(PAST).resolve(strict=True) == Path(PAST).absolute(), 'Expected local Past checkpoint')
        scripts[PAST] = Path(PAST).read_bytes()
        scripts[release.exe] = release.binary.read_bytes()
        for name, data in scripts.items():
            require(digest(data) == expected[name], 'Changed ' + name)
            file = overlay/name
            file.parent.mkdir(parents=True, exist_ok=True)
            with file.open('xb') as out:
                out.write(data)
        queue = jobs(base['jobs'], release)
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in queue], expected, overlay/'bun')
        (root/'lanes.json').write_bytes(windows_json([[j['name']] for j in queue]))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        overlay.rename(Path(tmp)/'assembled')
        result = verify(root, base, expected, Path(tmp)/'check', release)
        root.rename(target)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
