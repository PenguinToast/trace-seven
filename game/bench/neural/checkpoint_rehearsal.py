"""Rehearse sparse restart of the E428 Windows CPU smoke in fresh directories.

From game/ with Bun, the CPU pack libraries and the training Python:
python -B bench/neural/checkpoint_rehearsal.py .neural/window-test --exe SIM
Use --check for the two existing local run directories. Never load a worker
checkpoint from an external source. No changes to the pinned queue payload.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import checkpoint_window as window
from checkpoint_window import require, regular, digest
import dual_queue
import index_replicates
import ordered_curve_plan as plan
import ordered_learner
from segment_plan import members, read_plan

JOB = Path('.neural/ppo-428-a')
INITIAL = ('experiment.json', 'queue.json', 'scratch.pt', 'lane0-workload.json', 'lane1-workload.json')
EXE = '80213cba4fb3f985587374d3d98798fa1a9f353bb4a55bab1941ddbe36209aae'


def read(path):
    return json.loads(regular(path).read_bytes())


def copy(source, dest):
    with dest.open('xb') as out:
        out.write(regular(source).read_bytes())


def snapshot(full, target, count):
    """Export only committed artifacts from a trusted, finished local pilot."""
    manifest = window.committed(full, count, rounds=4, mid=1)
    target.mkdir()
    for key in INITIAL:
        copy(full/key, target/key)
    for slot in range(2):
        lane = 'lane'+str(slot)
        (target/lane).mkdir()
        copy(full/lane/'args.json', target/lane/'args.json')
    for stem in manifest['markers']:
        marker = stem+'.ready.json'
        data = read(full/marker)
        copy(full/marker, target/marker)
        paths = list((full/stem).parent.glob(Path(stem).name+'.*.json'))
        paths.extend((full/(stem+ext) for ext in ('.json', '.pt')))
        seen = {'args.json': digest((full/stem).parent/'args.json')}
        for path in paths:
            name = path.relative_to(full).as_posix()
            if name == marker:
                continue
            suffix = name[len(stem):]
            key = suffix if suffix in data['files'] else path.name
            seen[key] = digest(path)
            if name not in manifest['omitted']:
                copy(path, target/name)
        require(seen == data['files'], 'Uncommitted artifact in CPU reference')
    stamp = target/'window.json'
    raw = json.dumps(manifest, sort_keys=True).encode()
    pin = sha256(raw).hexdigest()
    with stamp.open('xb') as f:
        f.write(raw)
    window.checked(target, pin, rounds=4, mid=1)
    return pin


def prepare(target, exe, full, count):
    reference, groups, files = read_plan(plan.TARGET)
    _, key, tools = dual_queue.plan(plan.TARGET)
    require(index_replicates.fingerprint([reference, groups, files]) == plan.PLAN
            and key == plan.LAUNCH and digest(exe) == EXE, 'Changed E428 worker or simulator')
    target.mkdir()
    members(plan.TARGET, reference, files, overlay=target, replace={'bun', plan.EXE})
    changes = {
        'queue_duplex.py': [('2 if smoke else ROUNDS', '4 if smoke else ROUNDS'),
                            ('2 if args.smoke else ROUNDS', '4 if args.smoke else ROUNDS')],
        'queue_curve.py': [('rounds = 2 if smoke else ROUNDS', 'rounds = 4 if smoke else ROUNDS')],
        'queue_ordered_curve.py': [('(2, 2, 2) if args.smoke', '(4, 2, 2) if args.smoke')],
    }
    if full:
        pin = snapshot(full/JOB, target/JOB, count)
        copy(HERE/'checkpoint_window.py', target/'checkpoint_window.py')
        changes['duplex_worker.py'] = [
            ('prefix, receipt = queue.prefix, queue.receipt',
             'import checkpoint_window as reader, functools\n'
             f'    prefix = functools.partial(reader.prefix, pin="{pin}", mid=1)\n'
             '    receipt = queue.receipt')]
        changes['queue_curve.py'].append(
            ('    perf = {}', '    import checkpoint_window as reader\n'
             f'    _round = reader.reviewer(root, "{pin}", rounds=4, mid=1)\n    perf = {{}}'))
    for tool in tools[2:]:
        if tool.suffix != '.py':
            continue
        source = regular(tool).read_text(encoding='utf8')
        for before, after in changes.pop(tool.name, []):
            require(source.count(before) == 1, 'Unexpected pinned pilot source')
            source = source.replace(before, after)
        (target/tool.name).write_text(source, encoding='utf8')
    require(not changes, 'Missing pilot adapter')
    args = reference['jobs'][0]['args']
    return [sys.executable, '-B', '-u', 'queue_ordered_curve.py', *args[:-1], str(exe), '--smoke']


def run(target, exe, full=None, count=5):
    cmd = prepare(target, exe, full, count)
    env = dict(os.environ, CUDA_VISIBLE_DEVICES='-1', OMP_NUM_THREADS='1', MKL_NUM_THREADS='1')
    with (target/'pilot.log').open('xb') as out, (target/'pilot.err').open('xb') as err:
        subprocess.run(cmd, cwd=target, stdout=out, stderr=err, env=env, check=True)


def compare(full, resumed, *, job=None, verify=None):
    """Check every new committed update, excluding wall times, and all panel rows."""
    import panel_pair_proof as proof
    if verify is None:
        verify = ordered_learner.verify
    root = JOB if job is None else Path(job['outputs'][0])
    full, resumed = full/root, resumed/root
    manifest = read(resumed/'window.json')
    count = manifest['count']
    expected = window.committed(full, count, rounds=4, mid=1)
    if job is not None:
        from window_archive import encode
        expected.update(version=2, job_sha256=sha256(encode(job)).hexdigest(), terminal=False)
    require(manifest == expected, 'Changed original commitments')
    require(all(digest(full/k) == digest(resumed/k) for k in INITIAL), 'Changed inputs')
    steps = 0
    for i in range(8):
        lane, j = 'lane'+str(i%2), i//2
        key = f'{lane}/{j:04d}'
        path = key+'.ready.json'
        spec = read(full/(lane+'-workload.json'))['rounds'][j]
        a, b = read(full/path), read(resumed/path)
        require(a['identity'] == b['identity'] and (i >= count or digest(full/path) == digest(resumed/path)),
                'Changed identity or restored prefix')
        if key+'.pt' in manifest['omitted']:
            require(not os.path.lexists(resumed/(key+'.pt')) and
                    manifest['omitted'][key+'.pt'] == digest(full/(key+'.pt')), 'Changed omission')
            for file in (full/lane).glob(f'{j:04d}.*json'):
                require(digest(file) == digest(resumed/lane/file.name), 'Changed historical evidence')
            continue
        require(digest(full/(key+'.pt')) == digest(resumed/(key+'.pt')) == b['files']['.pt']
                and proof._round(full/lane, j, spec, a)[0] == proof._round(resumed/lane, j, spec, b)[0]
                and verify(a['log']) == verify(b['log']), 'Changed update '+key)
        if i >= count:
            steps += next(v['ppo']['steps'] for v in a['log'] if 'ppo' in v)
    x, y = read(full/'study.json'), read(resumed/'study.json')
    require(not x['resumed'] and y['resumed'] and x['changes'] == y['changes']
            and [z['start_iteration'] for z in y['clock']['runs']] == [(count+1)//2, count//2],
            'Changed comparison or recovery order')
    names = ['direct', 'lane0-4', 'lane1-4', 'lane0-1', 'lane1-1']
    for result in (x, y):
        require([p['name'] for p in result['panels']] == names, 'Changed panel order')
    for name in names:
        for rival in ('medium', 'guarded', 'hard', 'past'):
            p = Path(name)/(rival+'.jsonl')
            require(digest(full/p) == digest(resumed/p), 'Changed panel '+str(p))
    return dict(restored=count, omitted=len(manifest['omitted']), fresh=8-count, steps=steps, panels=len(names))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('workspace', type=Path)
    p.add_argument('--check', action='store_true')
    p.add_argument('--exe', type=Path)
    p.add_argument('--count', type=int, choices=(5, 6, 7), default=5)
    args = p.parse_args()
    require(args.workspace.parent == Path('.neural') and args.workspace.resolve() == args.workspace.absolute(),
            'Use a fresh local work directory')
    full, resumed = args.workspace/'full', args.workspace/'resumed'
    if not args.check:
        require(args.exe is not None, 'Specify the E424 Windows CPU simulator')
        args.workspace.mkdir()
        run(full, args.exe.resolve(strict=True))
        run(resumed, args.exe.resolve(strict=True), full, args.count)
    print(json.dumps(compare(full, resumed)))
