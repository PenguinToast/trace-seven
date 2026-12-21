"""Offline package for the complementary 50/50 Runner controls.

From operator game/ with CUDA hidden, preview the Linux inventory or use
--smoke to rehearse all four Windows CPU starts and restarts. Neither mode
publishes a queue. --check verifies a staged directory without importing Torch.
Run individual CPU rehearsals with OMP_THREAD_LIMIT=1 for exact restarts.
"""
import argparse
from inspect import getsource
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import mixed_forward as mix
from response_plan import ACTIVE, ROUNDS, SMOKE, TRAIN, canonical, digest, require


# Preserve all original files, including the unused one-opponent worker.
ORIGINAL = '8cd095b61969c0677d9f90d2568af11d807034eda80bd4369b6729b7e2a77057'
ORIGINAL_CPU = '9dd7ffd80a99a0dcd9c5ee7de50adbb091863cca145c0e2e7a27f2f96cb27a4e'
INPUTS = '125d986324f465fc1e9ba73c72a56d73cf697641cd5b7311770c6d6300e85ada'
CPU_INPUTS = 'b5596aab4c2c248b7f41298476ae679796e06c9a5a20a1f35d80ce946780a856'
ORDER = (('a0', 0), ('b1', 1), ('a0', 1), ('b1', 0))
WORKER = 'bench/neural/mixed_worker.py'
ADDITIONS = {'source/bench/neural/mixed_forward.py', 'source/bench/neural/mixed_response.py',
             'source/'+WORKER, 'mixed.json'}


def jobs():
    """These are experiment identities, independent of any cloud queue or lease."""
    require(len(ORDER) == 4 and set(ORDER) == {(p, r) for p in ACTIVE for r in (0, 1)},
            'Missing or duplicated mixed response')
    return [dict(name=f'mixed-{p}-{r}', origin=p, replicate=r) for p, r in ORDER]


def lanes():
    return [[j['name'] for j in jobs()[i::2]] for i in range(2)]


def _schedule(root, smoke):
    import mixed_response as trial

    spec = json.loads((root/'schedule.json').read_bytes())
    bindings = {j['name']: trial.assignment(spec, j['origin'], j['replicate'], smoke, folder=root)
                for j in jobs()}
    updates, games = SMOKE if smoke else (ROUNDS, mix.GAMES)
    for origin in ACTIVE:
        path = root/(origin + ('-smoke' if smoke else '') + '.json')
        raw = path.read_bytes()
        require(digest(raw) == spec['pins'][origin]['smoke' if smoke else 'full'], 'Changed mixed openings')
        mix.validate_rounds(json.loads(raw)['rounds'], games=games)
        first, second = (bindings[f'mixed-{origin}-{r}'] for r in (0, 1))
        require(dict(first, replicate=1, schedule_sha256=second['schedule_sha256']) == second
                and first['seed'] == TRAIN[origin] and first['updates'] == updates
                and first['schedule_sha256'] != second['schedule_sha256'], 'Mismatched mixed pair')
    return dict(version=1, smoke=smoke, jobs=jobs(), lanes=lanes(), bindings=bindings,
                updates=updates, games_per_update=games, runners=['a1', 'b0'], games_per_runner=games//2)


def _worker():
    """Entry point for one independently staged job. No operator imports."""
    import argparse
    import json
    import os
    from pathlib import Path
    import sys
    import torch

    source = Path(__file__).resolve().parents[2]
    sys.path.insert(0, str(source/'bench/neural'))
    import mixed_response as trial
    from response_plan import ACTIVE, canonical, require

    cli = argparse.ArgumentParser()
    cli.add_argument('origin', choices=ACTIVE)
    cli.add_argument('replicate', type=int, choices=(0, 1))
    cli.add_argument('--output', type=Path, required=True)
    cli.add_argument('--resume', type=Path)
    cli.add_argument('--receipt-sha')
    cli.add_argument('--smoke', action='store_true')
    args = cli.parse_args()
    root = source.parent
    out = args.output
    require(Path.cwd() == source and source.name == 'source' and out.is_absolute()
            and out.parent.resolve(strict=True) == out.parent and not out.is_relative_to(root)
            and not os.path.lexists(out) and bool(args.resume) == bool(args.receipt_sha),
            'Expected a staged mixed job and a fresh external output directory')
    schedule = json.loads((root/'mixed.json').read_bytes())
    spec = json.loads((root/'schedule.json').read_bytes())
    name = f'mixed-{args.origin}-{args.replicate}'
    bound = trial.assignment(spec, args.origin, args.replicate, args.smoke, folder=root)
    require(schedule['smoke'] is args.smoke and canonical(schedule['bindings'][name]) == canonical(bound),
            'Unregistered mixed response')
    if args.smoke:
        require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(),
                'CPU rehearsal only')
        torch.set_num_threads(2)
    else:
        require(torch.cuda.device_count() == 1, 'One isolated training device required')
    os.environ['TRACE7_ENCODER_LIBRARY'] = str(root/('union_pack.dll' if args.smoke else 'libunion_pack.so'))
    exe = root/('trace7-sim.exe' if args.smoke else 'trace7-sim')
    restart = trial.resume(root, spec, args.origin, args.replicate, args.resume, args.receipt_sha,
                           smoke=args.smoke) if args.resume else None
    trial.run(root, spec, args.origin, args.replicate, out, exe, smoke=args.smoke, restart=restart)


def _inventory(root):
    root = Path(root).absolute()
    require(root.resolve(strict=True) == root and root.is_dir(), 'Expected an ordinary package directory')
    files = {}

    def collect(folder):
        for path in folder.iterdir():
            require(not path.is_symlink() and path.resolve(strict=True) == path, 'Unsafe mixed package member')
            if path.is_dir():
                collect(path)
            else:
                require(path.is_file(), 'Irregular mixed package member')
                files[path.relative_to(root).as_posix()] = digest(path.read_bytes())

    collect(root)
    return files


def inspect(root, *, smoke=False):
    """Return the exact logical inventory, independently checked from bytes on disk."""
    require(type(smoke) is bool, 'Expected explicit mixed package kind')
    files = _inventory(root)
    base = {k: v for k, v in files.items() if k not in ADDITIONS}
    require(digest(canonical(base)) == (ORIGINAL_CPU if smoke else ORIGINAL), 'Changed response inputs')
    require(ADDITIONS <= files.keys() and digest(canonical(files)) == (CPU_INPUTS if smoke else INPUTS),
            'Changed mixed control package')
    return files


def schedule(root, *, smoke=False):
    """Read the sealed assignments without executing any packaged code."""
    files = inspect(root, smoke=smoke)
    raw = (Path(root)/'mixed.json').read_bytes()
    require(digest(raw) == files['mixed.json'], 'Mixed schedule changed during inspection')
    plan = json.loads(raw)
    require(plan['smoke'] is smoke and plan['jobs'] == jobs() and plan['lanes'] == lanes(),
            'Unexpected mixed schedule')
    return plan


def _assemble(root, smoke):
    import response_package

    original = response_package.stage(root, smoke=smoke)
    require(digest(canonical(original)) == (ORIGINAL_CPU if smoke else ORIGINAL), 'Unsealed response inputs')
    scripts = {name: (HERE/name).read_bytes().replace(b'\r\n', b'\n')
               for name in ('mixed_forward.py', 'mixed_response.py')}
    # This small entry point travels without the operator or queues.
    scripts['mixed_worker.py'] = (getsource(_worker) + "\nif __name__ == '__main__':\n    _worker()\n").encode()
    for name, code in scripts.items():
        compile(code, name, 'exec')
        with (root/'source/bench/neural'/name).open('xb') as out:
            out.write(code)
    with (root/'mixed.json').open('xb') as out:
        out.write(canonical(_schedule(root, smoke)))


def stage(root, *, smoke=False):
    """Assemble and verify before publishing to a caller-supplied fresh local path."""
    target = Path(root).absolute()
    require(type(smoke) is bool and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1',
            'Stage mixed controls on the CPU operator')
    require(target.parent.resolve(strict=True) == target.parent and not os.path.lexists(target),
            'Expected a new mixed package directory')
    with TemporaryDirectory(dir=target.parent) as temp:
        staged = Path(temp)/'package'
        _assemble(staged, smoke)
        files = inspect(staged, smoke=smoke)
        require(not os.path.lexists(target) and target.parent.resolve(strict=True) == target.parent,
                'Mixed package destination changed')
        staged.rename(target)
        return files


def rehearse():
    """Each smoke restart must reproduce the full checkpoint, AdamW, RNG and audit."""
    import torch
    import mixed_response as trial
    from specialist_smoke import equal

    with TemporaryDirectory(dir=Path('.neural').resolve()) as temp:
        workspace = Path(temp)
        root = workspace/'package'
        files = stage(root, smoke=True)
        spec = json.loads((root/'schedule.json').read_bytes())
        # The shared driver requests two threads. Across fresh processes its
        # CPU reductions can differ by a few ULPs even with identical actions.
        # Limit just these smoke subprocesses. Keep the full training recipe.
        options = dict(cwd=root/'source', check=True, stdout=subprocess.DEVNULL,
                       env=dict(os.environ, OMP_THREAD_LIMIT='1'))
        for job in schedule(root, smoke=True)['jobs']:
            origin, rep = job['origin'], job['replicate']
            start = workspace/job['name']
            resumed = workspace/(job['name']+'-resumed')
            run = [sys.executable, '-IB', WORKER, origin, str(rep), '--smoke']
            subprocess.run([*run, '--output', start], **options)
            trial.verify_prefix(root, spec, origin, rep, start, 1, smoke=True)
            checked = trial.verify(root, spec, origin, rep, start, smoke=True)
            receipt = start/'0000.response.json'
            subprocess.run([*run, '--output', resumed, '--resume', receipt,
                            '--receipt-sha', digest(receipt.read_bytes())], **options)
            equal(*(torch.load(folder/'0001.pt', map_location='cpu', weights_only=True)
                    for folder in (start, resumed)))
            print(job['name'], checked['counts']['games'], checked['age'], 'restart matched', flush=True)
        require(files == inspect(root, smoke=True), 'Worker changed staged inputs')
        return files


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--smoke', action='store_true')
    parser.add_argument('--check', type=Path)
    args = parser.parse_args()
    if args.check:
        files = inspect(args.check, smoke=args.smoke)
    elif args.smoke:
        files = rehearse()
    else:
        with TemporaryDirectory(dir=Path('.neural').resolve()) as folder:
            files = stage(Path(folder)/'package')
    print(json.dumps(dict(files=len(files), inventory=digest(canonical(files)), lanes=lanes())))
