"""E383: run one pinned E367 compact arm, resuming via its native boundary.

The parent verifies the archive, schedule and original transferred weights.
Run each worker in its own interpreter with the frozen trainer on sys.path.
"""
from contextlib import nullcontext
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time
from unittest.mock import patch

import queue_duplex
from queue_horizon import SCRIPTS
import queue_native as queue
from queue_native import artifacts


def command(root: Path, arm: str, seed: int, exe: Path, smoke: bool) -> list[str]:
    if arm not in ('control', 'recent') or type(seed) is not int or seed <= 0:
        raise ValueError('Expected control or recent and a positive training seed')
    argv = queue_duplex.command(root, 0, seed, exe, smoke)
    argv[:2] = [str(root/'workload.json'), str(root/arm)]
    argv[argv.index('--iterations')+1] = '2' if smoke else '32'
    # E367's optional prefill schedule excludes relation attention.
    argv.remove('--ppo-no-prefill')
    argv.append('--resumable')
    if arm == 'recent':
        argv.extend(['--recent-seed', '319'])
    return argv


def _files(folder, i):
    files = artifacts(folder, i)
    files['args.json'] = queue.digest(folder/'args.json')
    for kind in ('retry', 'referee', 'combined'):
        path = folder/f'{i:04d}.{kind}.json'
        if path.exists():
            files[path.name] = queue.digest(path)
    return files


def _check(log, i, n):
    if ([r['verified'] for r in log if 'verified' in r] != [n]
            or [(r['iteration'], r['games'], r['teacher_free']) for r in log if 'iteration' in r]
            != [(i, n, True)] or sum('ppo' in r for r in log) != 2 or not log[-1]['total_s'] > 0):
        raise ValueError('Incomplete audited two-pass update')


def worker(script: Path, argv: list[str]):
    start = time.monotonic()
    if script.name != 'native.py' or queue.digest(script) != SCRIPTS['native.py']:
        raise ValueError('Changed E367 trainer')
    sys.path.insert(0, str(script.resolve().parent))
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    import native
    import native_resume
    import torch

    folder = Path(argv[1])
    root = folder.parent
    opts = native.arguments(argv)
    smoke = opts.device == 'cpu'
    if (script.resolve() != Path(native.__file__).resolve()
            or argv != command(root, folder.name, opts.seed, opts.exe, smoke) or folder.is_symlink()):
        raise ValueError('Changed E367 trainer or Recent command')
    count, n = opts.iterations, (2 if smoke else 432)
    identity = dict(args=argv, worker=queue.digest(script), torch=str(torch.__version__),
                    experiment=queue.digest(root/'experiment.json'),
                    workload=queue.digest(argv[0]), initial=queue.digest(opts.checkpoint))
    # Reuse the queue's contiguous-prefix check with the E367 repair artifacts.
    with patch.object(queue, 'artifacts', _files):
        done = queue.prefix(folder, identity, count)
    for i, marker in enumerate(done):
        _check(marker['log'], i, n)
        for row in marker['log']:
            print(json.dumps(row), flush=True)
    cursor = len(done)
    if cursor == count:
        return

    # Quarantine an interrupted round, including any stale dispute files.
    for i in range(cursor, count):
        for path in folder.glob(f'{i:04d}.*'):
            if path.suffix in ('.json', '.pt'):
                path.replace(path.with_name(path.name+'.partial'))

    elapsed = done[-1]['wall_s'] if done else 0.
    snapshot = native_resume.Boundary.snapshot
    load = native_resume.load
    pending = None
    log = []

    def restore(*args):
        # torch.load loses the shared key identities of AdamW 'step' with
        # the outer checkpoint and 'lr' with the resume recipe. Re-intern
        # those keys so a restarted worker saves the same pickle bytes.
        model, state = load(*args)
        opt = state['optimizer']
        for mapping in [*opt['state'].values(), *opt['param_groups']]:
            items = tuple(mapping.items())
            mapping.clear()
            mapping.update((sys.intern(k), v) for k, v in items)
        return model, state

    def capture(boundary, *args):
        nonlocal pending
        state = snapshot(boundary, *args)
        if (pending is not None or state['next_iteration'] != cursor + 1
                or state['initial_sha256'] != identity['initial'] or not state['teacher_free']
                or state['workload_sha256'] != identity['workload']):
            raise ValueError('Unexpected native restart boundary')
        pending = state['rng']
        return state

    def record(line, **kw):
        nonlocal cursor, pending
        print(line, **kw)
        log.append(json.loads(line))
        if 'total_s' not in log[-1]:
            return
        _check(log, cursor, n)
        if pending is None:
            raise ValueError('Unverified restart boundary')
        if opts.output != folder:
            # The original args.json must remain byte-identical for all markers.
            for path in opts.output.glob(f'{cursor:04d}.*'):
                if path.suffix in ('.json', '.pt'):
                    path.replace(folder/path.name)
        queue.receipt(folder/f'{cursor:04d}.ready.json',
                      dict(identity=identity, files=_files(folder, cursor), log=log, segment=start,
                           wall_s=elapsed + time.monotonic()-start, shuffle=pending['shuffle'],
                           cpu=pending['cpu'].tolist(),
                           cuda=None if smoke else pending['cuda'].tolist()))
        cursor += 1
        log.clear()
        pending = None

    # The old queue_native model.load substitution would attach the head
    # twice. Native --resume loads the trained head, RNG and AdamW directly.
    with TemporaryDirectory(dir=root.parent) if done else nullcontext() as temp:
        if done:
            opts.resume = folder/f'{cursor-1:04d}.pt'
            opts.resume_sha256 = done[-1]['files']['.pt']
            opts.checkpoint = None
            opts.output = Path(temp)/folder.name
        with (queue.allow_folder(folder), patch.object(native, 'print', record, create=True),
              patch.object(native_resume, 'load', restore),
              patch.object(native_resume.Boundary, 'snapshot', capture)):
            native.run(opts)
    if cursor != count or log or pending is not None:
        raise ValueError('Incomplete native worker')
