"""Prepare two teacher-free, three-arm memory trials from the frozen E253 inputs.

From game/ use python -B bench/neural/turn_plan.py, then --check to verify.
This module has no worker deployment or lease acquisition path.
"""
import argparse
import ast
from hashlib import sha256
import json
import os
from pathlib import Path, PurePosixPath
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
from dual_report import require
from index_replicates import fingerprint
from scale import arguments
from segment_plan import members, read_plan, windows_json
import structure_replicates as structure


SOURCE = Path('.neural') / structure.LONG_RECENT
TARGET = Path('.neural') / structure.TURN_MEMORY
OLD = structure.STUDIES[SOURCE.name]
STUDY = structure.STUDIES[TARGET.name]
PREFIX = '.neural/recent-source/'
MODULES = PREFIX + 'bench/neural/'


def jobs(base):
    """Only deal streams, training seeds, outputs and the memory rule change."""
    result, groups = [], []
    for i, (old, (seed, number)) in enumerate(zip(OLD.seeds, STUDY.seeds.items(), strict=True)):
        control, recent, compare = base['jobs'][3*i:3*i+3]
        lane = []
        for suffix in STUDY.jobs:
            name = f'{seed}-{suffix}'
            if suffix.startswith('pair-'):
                _, left, right = suffix.split('-')
                argv = [compare['args'][0], f'.neural/{seed}-scratch-{left}',
                        f'.neural/{seed}-scratch-{right}', *compare['args'][3:]]
                outputs = []
            else:
                arm = suffix.removeprefix('scratch-')
                template = recent if arm != 'base' else control
                argv = [a.replace(old, seed) for a in template['args']]
                argv[1] = '.neural/' + name
                argv[argv.index('--training-seed')+1] = str(number)
                if arm != 'base':
                    argv[argv.index('--fork-relation')+1] = STUDY.variants[arm]['mode']
                outputs = [argv[1]]
            result.append(dict(name=name, args=argv, outputs=outputs))
            lane.append(name)
        groups.append(lane)
    return result, groups


def verify_jobs(queue, groups):
    require([j['name'] for j in queue] == [name for group in groups for name in group], 'Wrong job order')
    by_name = {item['name']: item for item in queue}
    for lane, (seed, number) in zip(groups, STUDY.seeds.items(), strict=True):
        require(lane == [seed + '-' + job for job in STUDY.jobs], 'Wrong device or seed')
        baseline = '.neural/' + lane[0]
        control = None
        for job, name in zip(STUDY.jobs, lane, strict=True):
            spec = by_name[name]
            argv = spec['args']
            if job.startswith('pair-'):
                _, left, right = job.split('-')
                require(argv == [MODULES + 'fork_curve.py', f'.neural/{seed}-scratch-{left}',
                                 f'.neural/{seed}-scratch-{right}', '--lane', 'scratch', '--json']
                        and spec['outputs'] == [], 'Wrong comparison')
                continue
            arm = job.removeprefix('scratch-')
            opts = vars(arguments(argv[1:]))
            require(argv[0] == MODULES + 'scale.py' and spec['outputs'] == ['.neural/' + name]
                    and opts.pop('directory') == Path('.neural') / name
                    and opts.pop('initial_panels') == (None if arm == 'base' else Path(baseline))
                    and opts.pop('fork_relation') == (None if arm == 'base' else STUDY.variants[arm]['mode']),
                    'Wrong fork, starting panel or outputs')
            if control is None:
                control = opts
            require(control == opts and opts['training_seed'] == number and opts['deals'] == seed
                    and opts['control_cache'] == Path('.neural') / (seed + '-controls')
                    and opts['at'] == structure.START and opts['total'] == STUDY.panels[-1]
                    and opts['eval_games'] == 144 and opts['eval_every'] == 4096 and opts['lane'] == 'scratch',
                    'Unmatched training or evaluation settings')


def additions(directory):
    """Keep the original worker recipe. Expand the cache key to cover both memory implementations."""
    scripts = {}
    for name in ('model.py', 'recent.py', 'turn_memory.py', 'relation_fork.py'):
        source = HERE / name
        require(source.resolve(strict=True) == source and source.is_file(), 'Unexpected module path')
        scripts[MODULES + name] = source.read_bytes().replace(b'\r\n', b'\n')
    worker = MODULES + 'train.py'
    original = (directory / worker).read_bytes().replace(b'\r\n', b'\n')
    anchor = b"'bench/neural/recent.py',"
    require(original.count(anchor) == 1, 'Unexpected E253 cache definition')
    scripts[worker] = original.replace(anchor, anchor + b" 'bench/neural/turn_memory.py', 'bench/neural/relation_fork.py',")
    return scripts


def identities(folder):
    """Calculate the packaged worker's POSIX fingerprints without executing its code."""
    neural = folder / 'bench/neural'
    tree = ast.parse((neural / 'train.py').read_bytes())
    fn, = [node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name == 'reference_hash']
    loop, = [node for node in fn.body if isinstance(node, ast.For)]
    ref = sha256()
    for pattern in ast.literal_eval(loop.iter):
        for path in sorted(folder.glob(pattern), key=lambda p: PurePosixPath(p.relative_to(folder).as_posix())):
            ref.update(path.relative_to(folder).as_posix().encode() + b'\0')
            ref.update(path.read_bytes().replace(b'\r\n', b'\n') + b'\0')
    source = sha256(ref.hexdigest().encode())
    for path in sorted(neural.glob('*.py'), key=lambda p: p.name):
        if not path.name.startswith('test_') and path.name != 'curve.py':
            source.update(path.read_bytes().replace(b'\r\n', b'\n'))
    return ref.hexdigest(), source.hexdigest()


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd() / SOURCE
            and TARGET.resolve() == Path.cwd() / TARGET, 'Expected checkout-local queues')
    base, lanes, manifest = read_plan(SOURCE)
    require(fingerprint([base, lanes, manifest]) == OLD.manifest and dual_queue.plan(SOURCE)[1] == OLD.launch,
            'Expected frozen E253 inputs')
    queue, groups = jobs(base)
    verify_jobs(queue, groups)
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = TARGET if check else Path(tmp) / TARGET.name
        overlay = Path(tmp) / TARGET.name / 'overlay'
        members(SOURCE, base, manifest, overlay=overlay)
        require(identities(overlay / PREFIX) == (OLD.reference, OLD.source), 'Wrong reference implementation')
        scripts = additions(overlay)
        for name, data in scripts.items():
            (overlay / name).write_bytes(data)
        reference, source = identities(overlay / PREFIX)
        files = manifest | {name: sha256(data).hexdigest() for name, data in scripts.items()}
        if not check:
            cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in queue], files, overlay / 'bun')
            (root / 'lanes.json').write_bytes(windows_json(groups))
            (root / 'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        plan, grouping, actual = read_plan(root)
        require(plan == dict(base, jobs=queue, inputs=plan['inputs']) and grouping == groups and actual == files,
                'Changed worker payload, registration or checkpoint')
        members(root, plan, files)
        pins = dict(reference=reference, source=source, manifest=fingerprint([plan, grouping, actual]),
                    launch=dual_queue.plan(root)[1])
        require(all(getattr(STUDY, k) == v for k, v in pins.items()), 'Unexpected pins ' + json.dumps(pins))
        preflight = structure.preflight(root)
        if not check:
            overlay.rename(Path(tmp) / 'assembled')
            root.rename(TARGET)
        return dict(**preflight, manifest=STUDY.manifest, inputs=plan['inputs'], files=len(files),
                    changed=sorted(k for k in files if manifest.get(k) != files[k]))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
