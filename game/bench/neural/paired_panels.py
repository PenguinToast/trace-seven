"""Evaluation-only E449 replay. Never run inside a training directory.

In TWO private copies of the original E449 input package, place the five
verified weights below .neural/window-a at PATHS, with no other job
outputs. Use the same pinned Bun executable on PATH and one visible GPU.
Run each arm once from its workspace, with this adapter outside the source:
    python -IB paired_panels.py serial window-a
    python -IB paired_panels.py paired window-a
    python -IB paired_panels.py compare window-a SERIAL_DIR PAIRED_DIR
Use window-b on the other GPU and reverse the order for a replication.
No training, confirmation games, old controls or changed game partitions.
"""
import argparse
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
from types import SimpleNamespace


SOURCE = Path('.neural/bounded-ab-source')
PAST = Path('.neural/long-d/horizon-past.pt')
RIVALS = ('hard', 'medium', 'guarded', 'past')
PATHS = {'direct': 'scratch.pt', **{f'lane{k}-{n}': f'lane{k}/{n-1:04d}.pt'
                                    for n in (40, 16) for k in (0, 1)}}
# Physical checkpoint hashes in window.verified.json, in PATHS order.
INITIAL = '5bf66678dd7cb15d7ea410abc8376f41cb47396deba8b77e3b4d7a2d71b9667c'
WEIGHTS = {
    'window-a': (INITIAL,
                 '59fe11513eae19b77a32ece5c7a05323419ab1c2c1d9aae09e8cd0f70bd4c52c',
                 '422344e1fea57be6c505b8733812ed4b1df2ae2ac758fc9f045e07f9df45611e',
                 '4db11104d04c6735d36c599f3feba76d3fbc26affe3859f153ae38f829b2b238',
                 'fbcf150aac17b15e1432e94458767c48569722217db2fded638a8cd68de3ef11'),
    'window-b': (INITIAL,
                 'e634cc74381aa34763eb16f0d562e8eaca32d0c5147b9bd53b0130dae1e94ba3',
                 '1291a65a4356bb2ea69ca36464391ab835b348ea9d798a46484cd530ff1d0389',
                 'e2c62f0c0b1cf161d9cecd83a1c8da68cc27cc0c6502f7c10e328e8e559d425f',
                 '763faed15dd7c850315ae88b968bba9c8d6b2b2b85ed20cea8901a33f7117c5d'),
}
# All 20 ordered JSONL files per terminal archive. Runtime-dependent
# identifiers are verified separately, not discarded between fresh arms.
ROWS = {'window-a': 'feedb3e1fab7bd1cc8c7b9ecae3b533d4d136cd3faeb71d7d3c951495b22d909',
        'window-b': '476dce85954c2a9594ff33c1e200d4eed41df02cf85b1b53e108ee3be730d2ee'}


def require(ok, why):
    if not ok:
        raise ValueError(why)


def digest(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()).hexdigest()


def file_hash(path):
    return sha256(path.read_bytes()).hexdigest()


def inputs(job):
    root = Path('.neural')/job
    require(root.resolve() == Path.cwd()/root and SOURCE.resolve() == Path.cwd()/SOURCE,
            'Expected a private E449 workspace')
    files = {p.as_posix(): file_hash(p) for p in SOURCE.rglob('*') if p.is_file()}
    bun = shutil.which('bun')
    require(bun and digest(files) == '9ad6a0dd0403e5a1b9e9e394375d1902fdc7ab73b3872e33beca7ad0cf4f81b6'
            and file_hash(PAST) == '0b732a7a920840653e977a30841ddc324bcd57efba395a6b07f01dea85b8a32b'
            and file_hash(Path(bun)) == '10702245766b225e70bbf6235fd6b47214fd94b4760d00ffaed8ab0df57ac235'
            and tuple(file_hash(root/p) for p in PATHS.values()) == WEIGHTS[job], 'Changed E449 input')
    return root, Path(str(root)+'-controls')


def groups(mode):
    require(mode in ('serial', 'paired'), 'Unknown panel order')
    names = tuple(PATHS)
    if mode == 'serial':
        return [(name,) for name in names]
    return [names[:1], names[1:3], names[3:]]


def verify_clock(clock, mode):
    """Monotonic readings refer to one host. Include startup and last exit."""
    require(clock['mode'] == mode and set(clock['children']) == set(PATHS), 'Unexpected panels')
    last, overlap = clock['start'], 0.
    require(math.isfinite(last) and math.isfinite(clock['end']), 'Invalid clock')
    for group in groups(mode):
        intervals = [clock['children'][name] for name in group]
        for launch, start, end, exit_time in intervals:
            require(last <= launch <= start < end <= exit_time <= clock['end'], 'Invalid panel sequence')
        if len(group) == 2:
            shared = min(t[2] for t in intervals) - max(t[1] for t in intervals)
            require(shared > 0, 'Warm evaluations did not overlap')
            overlap += shared
        last = max(t[3] for t in intervals)
    return dict(seconds=clock['end']-clock['start'], overlap_s=overlap)


def verify_rows(job, read):
    """Recheck every exported row, four caches, and cold/warm arena counts."""
    rows, caches = {}, {}
    for name in PATHS:
        for rival in RIVALS:
            stem = name+'/'+rival
            log = [json.loads(s) for s in read(stem+'.log').splitlines()]
            stats, = [r for r in log if 'control_cache_hits' in r]
            controls = 144 if rival == 'hard' else 288
            cold = name == 'direct'
            require(stats['control_cache_hits'] == (0 if cold else controls)
                    and stats['control_games'] == controls and stats['challenger_games'] == 288
                    and [r['arena']['games'] for r in log if 'arena' in r] == ([controls] if cold else [])+[288],
                    'Unexpected control replay or changed batch population')
            path = stem+'.jsonl'
            batch = rows[path] = [json.loads(s) for s in read(path).splitlines()]
            require(len(batch) == 288+controls, 'Incomplete panel')
            pair, = {(r.pop('control_key'), r.pop('control_reference')) for r in batch}
            key, checksum = pair
            require(len(key) == 64 and all(c in '0123456789abcdef' for c in key)
                    and pair == caches.setdefault(rival, pair) and stats['control_reference'] == checksum,
                    'Changed control identity')
            base = [r for r in batch if 'net' not in (r['corp'], r['runner'])]
            games = sorted((r['index'], r['corp'], r['runner'], r['outcome']) for r in base)
            cache = json.loads(read('cache/'+key+'.json'))
            require(len(base) == controls and digest([key, games]) == checksum
                    and cache == dict(controls=[r['outcome'] for r in base], checksum=checksum),
                    'Changed control reference or cache')
    require(digest(rows) == ROWS[job], 'Game rows differ from the verified E449 archive')
    return dict(rows=ROWS[job], caches=caches)


def verify_folder(root):
    """Also usable on the original extracted E449 terminal and sibling cache."""
    root = Path(root)
    job = root.name
    require(job in WEIGHTS and tuple(file_hash(root/p) for p in PATHS.values()) == WEIGHTS[job],
            'Unrecognized panel checkpoints')
    cache = root.with_name(job+'-controls')/'dev'

    def read(path):
        return ((cache/path[6:]) if path.startswith('cache/') else (root/path)).read_bytes()

    proof = verify_rows(job, read)
    require({p.name for p in cache.iterdir()} == {k+'.json' for k, _ in proof['caches'].values()},
            'Unexpected control files')
    return proof


def evidence(workspace, job, mode):
    root = Path(workspace)/'.neural'/job
    proof = verify_folder(root)
    clock = json.loads((root/'panel-clock.json').read_bytes())
    for name, record in clock['children'].items():
        require(name in PATHS and record[1:3] == json.loads((root/name/'clock.json').read_bytes()),
                'Child clock mismatch')
    return proof, verify_clock(clock, mode)


def child(job, name):
    os.environ['TRACE7_POLICY_THREADS'] = '6'
    root, cache = inputs(job)
    sys.path.insert(0, str((SOURCE/'bench/neural').resolve()))
    import profile_trial
    torch = profile_trial.torch
    require(torch.cuda.device_count() == 1, 'Expected one visible benchmark GPU')
    torch.set_num_threads(2)
    args = SimpleNamespace(directory=root, control_cache=cache, past=PAST, runtime='bun',
                           deals=job+'-dev', games=144, parallel=144, workers=12)
    start = time.monotonic()
    profile_trial.evaluate_candidate(args, name, root/PATHS[name], 'v9-pass')
    with (root/name/'clock.json').open('x') as f:
        json.dump([start, time.monotonic()], f)


def run(job, mode):
    root, cache = inputs(job)
    require({p.relative_to(root).as_posix() for p in root.rglob('*') if p.is_file()} == set(PATHS.values())
            and not any(p.is_symlink() for p in root.rglob('*')), 'Expected only the five private weights')
    cache.mkdir(exist_ok=False)
    times = {}
    clock = dict(mode=mode, children=times, start=time.monotonic())
    for group in groups(mode):
        children = {}
        try:
            for name in group:
                times[name] = [time.monotonic()]
                children[name] = subprocess.Popen([sys.executable, '-IB', __file__, 'child', job, name],
                                                  creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
            finished = {}
            while len(finished) < len(children):
                for name, process in children.items():
                    if name not in finished and process.poll() is not None:
                        finished[name] = time.monotonic()
                if len(finished) < len(children):
                    time.sleep(.05)
        finally:
            for name, process in children.items():
                process.wait()
        for name, process in children.items():
            require(process.returncode == 0, f'Failed panel {name}')
            times[name].extend(json.loads((root/name/'clock.json').read_bytes()))
            times[name].append(finished[name])
    clock['end'] = time.monotonic()
    verify_clock(clock, mode)
    inputs(job)
    with (root/'panel-clock.json').open('x') as f:
        json.dump(clock, f)
    return evidence('.', job, mode)[1]


def compare(job, serial, paired):
    first, a = evidence(serial, job, 'serial')
    second, b = evidence(paired, job, 'paired')
    require(first == second, 'Fresh panels used different controls')
    return dict(job=job, serial=a, paired=b, speedup=a['seconds']/b['seconds'], **first)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices=('serial', 'paired', 'compare', 'child'))
    parser.add_argument('job', choices=WEIGHTS)
    parser.add_argument('extra', nargs='*')
    args = parser.parse_args()
    if args.mode == 'child':
        label, = args.extra
        require(label in PATHS, 'Unknown panel')
        child(args.job, label)
    elif args.mode == 'compare':
        print(json.dumps(compare(args.job, *args.extra)))
    else:
        require(not args.extra, 'Expected no additional arguments')
        print(json.dumps(run(args.job, args.mode)))
