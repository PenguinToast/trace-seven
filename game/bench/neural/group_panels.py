"""E549. Run a cold development panel and two isolated pairs of warm panels.

Install beside queue_curve.py and substitute evaluate before the ordered-curve
wrapper checks both training prefixes. Keep the ordinary checkpoint paths,
control cache and five panel directories. Handshake files are private to the
parent, outside both archived roots.
"""
from contextlib import contextmanager
import json
import math
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import queue_native as queue
from queue_compact_recent import panel


SOURCE = Path('.neural/bounded-ab-source/bench/neural')
PAST = Path('.neural/long-d/horizon-past.pt')
LANES = ('lane0', 'lane1')
MID = {4: 1, 40: 16, 240: 120}
TIMEOUT = 2400


def _require(ok, why):
    if not ok:
        raise ValueError('Grouped evaluation: '+why)


def _args(job, end):
    _require(re.fullmatch(r'[a-z0-9]+(?:-[a-z0-9]+)*', job) and end in MID, 'invalid study')
    root = Path('.neural')/job
    cache = Path(str(root)+'-controls')
    smoke = end == 4
    games = 2 if smoke else 144
    trial = SOURCE/'native_trial.py'
    for path in (root, cache, PAST, trial):
        _require(path.resolve() == Path.cwd()/path and not path.is_symlink(), 'aliased input or cache')
    info = queue.read(root/'queue.json')
    _require(info['args'][0] == root.as_posix() and info['args'][1] == '--window-curve'
             and (info['args'][-1] == '--smoke') == smoke
             and (smoke or info['args'][2] == str(end))
             and queue.digest(trial) == info['trial'] and queue.digest(PAST) == info['past'],
             'changed job, evaluation source or Past')
    return SimpleNamespace(directory=root, control_cache=cache, past=PAST, runtime='bun',
                           deals=job+'-dev', games=games, parallel=games, workers=2 if smoke else 12,
                           trial=trial, iterations=end, smoke=smoke)


def _checkpoint(args, name):
    root = args.directory
    if name == 'direct':
        checkpoint = root/'scratch.pt'
        sha = queue.read(root/'experiment.json')['initial']
    else:
        _require(name in {f'{lane}-{n}' for lane in LANES for n in (args.iterations, MID[args.iterations])},
                 'unexpected panel')
        lane, n = name.split('-')
        checkpoint = root/lane/f'{int(n)-1:04d}.pt'
        marker = checkpoint.with_suffix('.ready.json')
        _require(marker.resolve(strict=True) == Path.cwd()/marker, 'aliased training receipt')
        sha = queue.read(marker)['files']['.pt']
    _require(checkpoint.resolve(strict=True) == Path.cwd()/checkpoint and queue.digest(checkpoint) == sha
             and (root/name).resolve() == Path.cwd()/root/name, 'changed checkpoint or output path')
    return checkpoint, sha


def _report(args, name, expected):
    """Reconstruct the native contrast input from the child's ordinary artifacts."""
    import profile_trial as profile
    folder = args.directory/name
    checkpoint, sha = _checkpoint(args, name)
    _require(sha == expected and {p.name for p in folder.iterdir()} ==
             {'plan.json', 'report.json', *(f'{o}.{ext}' for o in profile.FINAL for ext in ('log', 'jsonl'))}
             and all(p.is_file() and not p.is_symlink() for p in folder.iterdir()), 'incomplete panel')
    plan = queue.read(folder/'plan.json')
    settings = queue.read(folder/'report.json')['settings']
    _require(plan['checkpoint'] == sha and plan['past'] == queue.digest(args.past)
             and settings['deals'] == args.deals and settings['checkpoint'] == sha
             and settings['past'] == plan['past'], 'changed panel identity')
    common = plan['common']
    for flag, value in (('--checkpoint', checkpoint), ('--control-cache', args.control_cache),
                        ('--games', args.games), ('--workers', args.workers), ('--parallel', args.parallel),
                        ('--deals', args.deals), ('--runtime', args.runtime)):
        _require(common.count(flag) == 1 and common[common.index(flag)+1] == str(value), 'changed '+flag)
    rows = profile.read_rows([folder/(o+'.jsonl') for o in profile.FINAL])
    result = profile.checked(rows, args.games, 'v9-pass', sha)
    # Run the same checkpoint, cache-hit and per-rival population checks on
    # readback. The patched callback never starts a simulator.
    with patch.object(profile, 'evaluate_candidate', return_value=result):
        return panel(args, name, checkpoint, sha, warm=name != 'direct')


def _stamp(record, key):
    record[key] = time.monotonic()
    record['unix_'+key] = time.time()


def _child(job, name, rounds, expected, token):
    _require(re.fullmatch(r'group-[a-z0-9_]+', token) and Path(token).resolve(strict=True) == Path.cwd()/token,
             'invalid private handshake')
    folder = Path(token)
    args = _args(job, int(rounds))
    checkpoint, sha = _checkpoint(args, name)
    _require(sha == expected, 'changed worker input')
    sys.path.insert(0, str(SOURCE.resolve()))
    import profile_trial as profile
    _require(Path(profile.__file__).resolve() == SOURCE.resolve()/'profile_trial.py', 'wrong panel source')
    if not args.smoke:
        _require(profile.torch.cuda.device_count() == 1, 'expected one assigned GPU')
    profile.torch.set_num_threads(2)
    # Do not count interpreter imports or barrier waiting as overlapping gameplay.
    (folder/(name+'.ready')).touch(exist_ok=False)
    deadline = time.monotonic()+TIMEOUT
    while not (folder/'go').is_file():
        if time.monotonic() >= deadline:
            raise TimeoutError('Panel start barrier expired')
        time.sleep(.01)
    ticks = {}
    _stamp(ticks, 'start')
    if (args.directory/name).exists():
        _report(args, name, sha)
    else:
        panel(args, name, checkpoint, sha, warm=name != 'direct')
    _stamp(ticks, 'end')
    with (folder/(name+'.json')).open('x') as out:
        json.dump(ticks, out, allow_nan=False)


def _spawn(args, name, sha, folder):
    command = [sys.executable, '-IB', str(HERE/'group_panels.py'), args.directory.name, name,
               str(args.iterations), sha, folder.name]
    env = dict(os.environ, TRACE7_POLICY_THREADS='2' if args.smoke else '6')
    if args.smoke:
        env['CUDA_VISIBLE_DEVICES'] = '-1'
    return subprocess.Popen(command, env=env, stdin=subprocess.DEVNULL, start_new_session=os.name == 'posix',
                            creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))


def _stop(children):
    """Never signal a reaped PID. Each Linux child owns a new group including Bun."""
    for p in children:
        if p.poll() is not None:
            continue
        try:
            if os.name == 'posix':
                os.killpg(p.pid, signal.SIGKILL)
            else:
                p.kill()
        except ProcessLookupError:
            pass
    deadline = time.monotonic()+5
    for p in children:
        p.wait(timeout=max(0., deadline-time.monotonic()))


@contextmanager
def _interruptible():
    def stop(*_):
        raise SystemExit('Interrupted development evaluation')

    previous = signal.signal(signal.SIGTERM, stop)
    try:
        yield
    finally:
        signal.signal(signal.SIGTERM, previous)


def _group(args, names, hashes):
    records, processes = {}, {}
    restored = any((args.directory/name).exists() for name in names)
    with tempfile.TemporaryDirectory(prefix='group-', dir=Path.cwd()) as tmp, _interruptible():
        folder = Path(tmp)
        deadline = time.monotonic()+TIMEOUT
        try:
            for name in names:
                record = records[name] = dict(name=name)
                _stamp(record, 'launch')
                processes[name] = _spawn(args, name, hashes[name], folder)
            pending = set(names)
            released = False
            while pending:
                if time.monotonic() >= deadline:
                    raise TimeoutError('Development panel group expired')
                for name in tuple(pending):
                    rc = processes[name].poll()
                    if rc is not None:
                        _stamp(records[name], 'exit')
                        if rc or not released:
                            raise RuntimeError(f'Panel {name} exited unexpectedly ({rc})')
                        pending.remove(name)
                if not released and all((folder/(n+'.ready')).is_file() for n in names):
                    (folder/'go').touch(exist_ok=False)
                    released = True
                if pending:
                    time.sleep(.01)
        except BaseException:
            _stop(list(processes.values()))
            raise
        for name, record in records.items():
            path = folder/(name+'.json')
            _require(path.is_file() and not path.is_symlink() and path.stat().st_size < 512, 'missing clock')
            ticks = queue.read(path)
            _require(set(ticks) == {'start', 'end', 'unix_start', 'unix_end'}
                     and all(type(t) in (int, float) and math.isfinite(t) for t in ticks.values()), 'invalid clock')
            record.update(ticks)
        for prefix in ('', 'unix_'):
            _require(all(r[prefix+'launch'] <= r[prefix+'start'] < r[prefix+'end'] <= r[prefix+'exit']
                         for r in records.values()), 'invalid child window')
            if not restored:
                _require(max(r[prefix+'start'] for r in records.values())
                         < min(r[prefix+'end'] for r in records.values()), 'no active panel overlap')
    return list(records.values())


def evaluate(trial, args, initial):
    """Substitute for queue_curve.evaluate. Always return canonical lane order."""
    expected = _args(args.directory.name, args.iterations)
    _require(all(getattr(args, k) == v for k, v in vars(expected).items()), 'different development settings')
    end, mid = args.iterations, MID[args.iterations]
    groups = [('direct',), *(tuple(f'{lane}-{n}' for lane in LANES) for n in (end, mid))]
    hashes = {name: _checkpoint(args, name)[1] for group in groups for name in group}
    _require(hashes['direct'] == initial, 'changed parent')
    times, results = [], {}
    for names in groups:
        times.extend(_group(args, names, hashes))
        for name in names:
            results[name] = _report(args, name, hashes[name])
    changes = {str(n): {lane: list(trial.contrast(results['direct'], results[f'{lane}-{n}']))
                        for lane in LANES} for n in (end, mid)}
    changes[f'{mid}_to_{end}'] = {lane: list(trial.contrast(results[f'{lane}-{mid}'], results[f'{lane}-{end}']))
                                  for lane in LANES}
    return times, changes


if __name__ == '__main__':
    _child(*sys.argv[1:])
