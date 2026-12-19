"""Lock E367 to the semantic engine, two new full references and original compact weights.

From game/ with the research PyTorch interpreter and Bun available:
python -B bench/neural/horizon_plan.py
python -B bench/neural/horizon_plan.py --check
"""
import argparse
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
from boost_plan import TREE, PREFIX
from bounded_replicates import SAMPLE
from dual_report import digest, require
from horizon_inputs import SCRATCH, PAST, REFERENCES, ORIGINS
from horizon_spec import HORIZON, HORIZON_REGISTRATIONS, HORIZON_WORKLOADS
from index_replicates import fingerprint
from queue_horizon import SCRIPTS
from segment_plan import members, read_plan, windows_json, control_reference


SOURCE = Path('.neural') / SAMPLE.root
TARGET = Path('.neural') / HORIZON.root
SIM = Path('.neural/linux-e367/trace7-sim')
SIM_SHA = 'e7771ac08da3f36fc74e482207a601d5148971fd85ce6ee39dace20114002c92'
EVAL = {REFERENCES[SCRATCH]: '927d13209718102a202e1eaca06040910e5c6ba6267a5e833269f911030f189c',
        REFERENCES[PAST]: '0b732a7a920840653e977a30841ddc324bcd57efba395a6b07f01dea85b8a32b'}
DRIVERS = ('native_trial.py', 'horizon_inputs.py')
ADDITIONS = ('cardAnimations.ts', 'engine/eventWindow.ts', 'engine/visitRig.ts', 'bench/neural/early_frame.py',
             'bench/neural/frame_stage.py', 'bench/neural/lists_wire.py', 'bench/neural/turn_memory.py')


def jobs(base):
    queue = []
    for original, (name, seed), order in zip(base['jobs'], HORIZON.seeds.items(),
                                            ('control-first', 'scaled-first'), strict=True):
        args = original['args'].copy()
        args[1] = '.neural/' + name
        i = args.index('--sample-order')
        args[i:i+2] = ['--horizon-order', order]
        for flag, value in (('seed', name), ('deals', name+'-dev'), ('training-seed', str(seed)),
                            ('scratch', REFERENCES[SCRATCH]), ('past', REFERENCES[PAST]),
                            ('control-cache', args[1]+'-controls'), ('exe', HORIZON.exe)):
            args[args.index('--'+flag)+1] = value
        queue.append(dict(name=name, args=args, outputs=[args[1], args[1]+'-controls']))
    return queue, [[j['name']] for j in queue]


def sources(manifest):
    """Read the E344 allowlist plus explicit new dependencies from fixed Git blobs."""
    paths = sorted({k.removeprefix(TREE) for k in manifest if k.startswith(TREE)} | set(ADDITIONS))
    queries = ''.join('4df156ec:game/' + path + '\n' for path in paths)
    stream = io.BytesIO(subprocess.check_output(['git', 'cat-file', '--batch'], cwd=HERE, input=queries.encode()))
    result = {}
    for path in paths:
        _, kind, length = stream.readline().split()
        require(kind == b'blob', 'Expected a pinned source file')
        result[TREE + path] = stream.read(int(length))
        require(stream.read(1) == b'\n', 'Missing source file boundary')
    require(not stream.read(), 'Unexpected source files')
    for name in DRIVERS:
        src = HERE/name
        require(src.resolve(strict=True) == src, 'Unexpected horizon driver')
        result[PREFIX+name] = src.read_bytes().replace(b'\r\n', b'\n')
    for name, pin in SCRIPTS.items():
        require(digest(result[PREFIX+name]) == pin, 'Changed horizon script ' + name)
    return result


def base_plan():
    plan, groups, files = read_plan(SOURCE)
    require(fingerprint([plan, groups, files]) == SAMPLE.manifest and dual_queue.plan(SOURCE)[1] == SAMPLE.launch
            and {k: files[k] for k in ORIGINS} == ORIGINS
            and {k for k in files if not k.startswith(TREE)} == {'bun', SAMPLE.exe, *ORIGINS},
            'Changed historical Scratch study')
    return plan, files


def schedules(tree, base):
    for seed, expected in HORIZON_WORKLOADS.items():
        raw = subprocess.check_output(['bun', '--no-env-file', '--no-install',
                                      str(tree / 'bench/rust/policy_probe.ts'), '--seed', seed,
                                      '--rounds', str(HORIZON.rounds), '--shards', '1', '--shard', '0'])
        rounds = json.loads(raw)['rounds']
        ordered = json.dumps([r['pairs'] for r in rounds], separators=(',', ':')).encode()
        require(digest(raw) == expected and digest(ordered) == HORIZON_REGISTRATIONS
                and len(rounds) == HORIZON.rounds, 'Unexpected schedule')
        for i, r in enumerate(rounds):
            seen = {k for pair in r['pairs'] for d in pair for k in (d['identity'], *d['cards'])}
            require(r['games'] == len(r['pairs']) == 432 and r['seed'] == f'{seed}/{i}/0'
                    and seen == set(base['cardIds']), 'Unexpected rotation or missing print')


def assemble(root, base, files, scripts):
    from model import schema
    import horizon_inputs

    overlay = root/'overlay'
    members(SOURCE, base, files, overlay=overlay, replace={SAMPLE.exe, PAST, *scripts})
    # Do not send the original reserved checkpoint to the worker. It only
    # receives the new evaluation copy. Keep the original Scratch for PPO.
    for name, data in scripts.items():
        p = overlay/name
        p.parent.mkdir(parents=True, exist_ok=True)
        with p.open('xb') as out:
            out.write(data)
    require(SIM.resolve(strict=True) == SIM.absolute() and digest(SIM.read_bytes()) == SIM_SHA,
            'Changed E365 simulator')
    (overlay/HORIZON.exe).write_bytes(SIM.read_bytes())
    spec = schema(2, 'bun')
    engine = overlay/TREE
    encoded = subprocess.check_output(['bun', '--no-env-file', '--no-install',
                                       str(engine/'bench/neural/sim.ts'), 'schema', '2'])
    require(json.loads(encoded) == spec, 'Packaged and local encoders disagree')
    schedules(engine, spec)
    original = Path(PAST)
    require(original.resolve(strict=True) == original.absolute(), 'Invalid original Past path')
    (overlay/PAST).parent.mkdir(parents=True, exist_ok=True)
    (overlay/PAST).write_bytes(original.read_bytes())
    horizon_inputs.prepare(overlay, spec)
    queue, lanes = jobs(base)
    cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in queue],
                      [*scripts, HORIZON.exe, SCRATCH, *EVAL], overlay/'bun')
    (root/'lanes.json').write_bytes(windows_json(lanes))
    (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))


def verify(root, base, files, scripts):
    plan, groups, actual = read_plan(root)
    queue, lanes = jobs(base)
    expected = {k: digest(v) for k, v in scripts.items()} | EVAL | {
        'bun': files['bun'], SCRATCH: ORIGINS[SCRATCH], HORIZON.exe: SIM_SHA}
    require(plan == dict(base, inputs=plan['inputs'], jobs=queue) and groups == lanes and actual == expected
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(actual, sort_keys=True).encode(),
            'Unexpected E367 inputs or orders')
    with tempfile.TemporaryDirectory(dir=root.parent) as tmp:
        members(root, plan, actual, overlay=Path(tmp))
        reference = control_reference(Path(tmp)/TREE, 'controls.py')
    _, launch, payload = dual_queue.plan(root)
    require([f.name for f in payload[2:]] == ['queue_pack.py', 'queue_native.py', 'queue_catalogue.py',
                                             'queue_horizon.py', 'lanes.json', 'gpu_load.py'],
            'Unexpected recovery scripts')
    key = fingerprint([plan, groups, actual])
    pins = dict(plan=key, launch=launch, inputs=plan['inputs'], files=len(actual), reference=reference)
    require(reference != SAMPLE.reference and (key, launch, reference) ==
            (HORIZON.manifest, HORIZON.launch, HORIZON.reference), 'Unexpected E367 pins ' + str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd()/SOURCE
            and TARGET.resolve() == Path.cwd()/TARGET, 'Expected checkout-local plans in game/')
    base, files = base_plan()
    scripts = sources(files)
    if check:
        return verify(TARGET, base, files, scripts)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/TARGET.name
        assemble(root, base, files, scripts)
        result = verify(root, base, files, scripts)
        (root/'overlay').rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
