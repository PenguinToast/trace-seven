"""Restart the frozen adapt-a and reuse-a drivers at audited iteration boundaries.

Run from game/ as queue_native.py PATH/TO/native_trial.py ORIGINAL_ARGUMENTS.
The driver and worker retain their original parsers, optimizer, updates, audit
and comparison checks. The controller must restore an immutable snapshot of
the same job, input files and environment. A .pt alone is not a commit point.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import time
from types import SimpleNamespace
from unittest.mock import patch


WORKER = 'bf5451c7b95c17dd9b0ac7fd545f694f184ee3f38a1d6a5bad3bdc31ebcede27'
TRIALS = {'7e395216ee60962563b3272a688c013ae611346e4e66a09877ed6c5d3cd177a0': 'adapt',
          '14d1585fd9cf1401ea6f1393070c63482f6811d2df024f24bed97bf672947ecd': 'reuse'}


def digest(path):
    return sha256(Path(path).read_bytes()).hexdigest()


def receipt(path, data):
    temp = path.with_suffix('.partial')
    with temp.open('w', encoding='utf8') as out:
        json.dump(data, out, allow_nan=False)
        out.flush()
        os.fsync(out.fileno())
    temp.replace(path)


def read(path):
    return json.loads(path.read_bytes())


def artifacts(folder, i):
    base = folder / f'{i:04d}'
    required = ('.json', '.choices.json', '.audit.json', '.pt')
    optional = ('.provisional.json', '.disputed.json', '.disputes.json')
    return {ext: digest(base.with_suffix(ext)) for ext in (*required, *optional)
            if ext in required or base.with_suffix(ext).is_file()}


def prefix(folder, identity, count):
    result = []
    for i, marker in enumerate(sorted(folder.glob('*.ready.json'))):
        row = read(marker)
        if (i >= count or marker.name != f'{i:04d}.ready.json' or row['identity'] != identity
                or row['files'] != artifacts(folder, i)
                or [r['iteration'] for r in row['log'] if 'iteration' in r] != [i]
                or not row['log'][-1].get('total_s')):
            raise ValueError('Inconsistent saved native iteration')
        result.append(row)
    return result


def worker(script, argv, start):
    """Execute the pinned CLI in a fresh interpreter, as in native_trial."""
    import torch
    import learning
    import model

    folder = Path(argv[1])
    count = int(argv[argv.index('--iterations')+1])
    initial = Path(argv[argv.index('--checkpoint')+1])
    cuda = argv[argv.index('--device')+1] == 'cuda'
    identity = dict(args=argv, worker=digest(script), torch=str(torch.__version__),
                    experiment=digest(folder.parent/'experiment.json'),
                    workload=digest(argv[0]), initial=digest(initial))
    completed = prefix(folder, identity, count)
    for row in completed:
        for record in row['log']:
            print(json.dumps(record), flush=True)
    previous = completed[-1] if completed else None
    if len(completed) == count:
        return

    # A torn round might already have produced provisional/repair files. Keep
    # them out of the retry and out of the pinned arm comparison.
    for i in range(len(completed), count):
        for file in folder.glob(f'{i:04d}.*'):
            if file.suffix in ('.json', '.pt'):
                file.replace(file.with_name(file.name+'.partial'))

    orig_load, orig_epoch = model.load, learning.epoch
    log = []
    resume_optimizer = shuffle = None
    cursor = len(completed)
    elapsed = previous['wall_s'] if previous else 0.

    def load(path, spec, device):
        nonlocal resume_optimizer
        if previous and path == initial:
            net, state = orig_load(folder/f'{cursor-1:04d}.pt', spec, device)
            if (state['step'] != cursor*int(argv[argv.index('--epochs')+1])
                    or state['metadata']['source'] != str(initial)
                    or state['metadata']['teacher_free'] is not read_ancestry(initial)):
                raise ValueError('Unexpected restored model')
            resume_optimizer = state['optimizer']
            return net, state
        return orig_load(path, spec, device)

    def epoch(net, opt, seq, args, rng, **kw):
        nonlocal resume_optimizer, shuffle
        if previous and shuffle is None:
            if not resume_optimizer or opt.state_dict()['param_groups'] != resume_optimizer['param_groups']:
                raise ValueError('Missing or changed optimizer')
            opt.load_state_dict(resume_optimizer)
            resume_optimizer = None
            rng.bit_generator.state = previous['shuffle']
        shuffle = rng
        return orig_epoch(net, opt, seq, args, rng, **kw)

    # Only the module's own enumerate(rounds) uses this exact schedule shape.
    # Keep i global so filenames, optimizer steps, game counts and RNG streams
    # refer to the same deal as in the uninterrupted CLI.
    def items(values, offset=0):
        if (isinstance(values, list) and values and isinstance(values[0], dict)
                and set(values[0]) == {'seed', 'parallel', 'games', 'pairs'}):
            if len(values) != count or offset:
                raise ValueError('Unexpected round enumeration')
            if previous:
                torch.set_rng_state(torch.tensor(previous['cpu'], dtype=torch.uint8))
                if cuda:
                    torch.cuda.set_rng_state(torch.tensor(previous['cuda'], dtype=torch.uint8))
            return enumerate(values[cursor:], cursor)
        return enumerate(values, offset)

    def record(line, **kw):
        nonlocal cursor
        print(line, **kw)
        log.append(json.loads(line))
        if 'total_s' not in log[-1]:
            return
        if (shuffle is None or [r['iteration'] for r in log if 'iteration' in r] != [cursor]
                or len([r for r in log if 'ppo' in r]) != int(argv[argv.index('--epochs')+1])):
            raise ValueError('Unexpected native training log')
        receipt(folder/f'{cursor:04d}.ready.json',
                dict(identity=identity, log=log, files=artifacts(folder, cursor),
                     shuffle=shuffle.bit_generator.state, cpu=torch.get_rng_state().tolist(),
                     cuda=torch.cuda.get_rng_state().tolist() if cuda else None,
                     wall_s=elapsed + time.monotonic()-start))
        cursor += 1
        log.clear()

    with patch.object(model, 'load', load), patch.object(learning, 'epoch', epoch), \
            patch.object(sys, 'argv', [str(script), *argv]), allow_folder(folder):
        runpy.run_path(str(script), run_name='__main__', init_globals={'enumerate': items, 'print': record})
    if cursor != count or log:
        raise ValueError('Incomplete native worker')


def read_ancestry(initial):
    import torch
    return torch.load(initial, map_location='cpu', weights_only=True)['metadata']['teacher_free']


def allow_folder(folder):
    """Permit reopening exactly the known output folder, never other paths."""
    original = Path.mkdir

    def mkdir(path, mode=0o777, parents=False, exist_ok=False):
        return original(path, mode, parents, exist_ok or path == folder)
    return patch.object(Path, 'mkdir', mkdir)


def run(script, argv):
    import native_trial as trial
    import profile_trial

    args = trial.arguments(argv)
    root = args.directory
    lane = getattr(args, TRIALS[digest(script)])
    if not lane or args.validate or root.is_symlink():
        raise ValueError('Expected an adapt or reuse job')
    root.mkdir(parents=True, exist_ok=True)
    tag = root/'queue.json'
    identity = dict(args=argv, trial=digest(script), worker=WORKER, parent=digest(getattr(args, lane)),
                    past=digest(args.past), simulator=digest(args.exe))
    if not tag.exists() and not any(root.iterdir()):
        receipt(tag, identity)
    if read(tag) != identity:
        raise ValueError('Changed queued job')

    def transfer(source, path, base, profile, teacher_free):
        if path.exists():
            _, state = trial.load(path, dict(base, profile=profile), 'cpu')
            if (state['metadata']['transfer_from'] != digest(source)
                    or state['metadata']['teacher_free'] is not teacher_free):
                raise ValueError('Wrong transferred checkpoint')
            return
        temp = path.with_suffix('.partial')
        if temp.exists():
            temp.replace(temp.with_suffix('.interrupted'))
        profile_trial.transfer(source, temp, base, profile, teacher_free)
        temp.replace(path)

    def evaluate(options, name, candidate, arm):
        path, key = root/name, digest(candidate)
        marker = path/'panel.ready.json'
        def files():
            return {f: digest(path/f) for f in ['report.json', *(o+'.jsonl' for o in profile_trial.FINAL)]}
        if marker.is_file():
            if read(marker) != dict(checkpoint=key, arm=arm, files=files()):
                raise ValueError('Changed prior development panel')
            rows = profile_trial.read_rows([path/(o+'.jsonl') for o in profile_trial.FINAL])
            return profile_trial.checked(rows, options.games, arm, key)
        if path.exists():
            path.rename(path.with_name(f'{name}-{time.time_ns()}.partial'))
        result = profile_trial.evaluate_candidate(options, name, candidate, arm)
        receipt(marker, dict(checkpoint=key, arm=arm, files=files()))
        return result

    times = {}

    def launch(cmd, **kwargs):
        if Path(cmd[3]).resolve() != script.with_name('native.py').resolve():
            raise ValueError('Unexpected trial subprocess')
        folder = Path(cmd[5])
        markers = sorted(folder.glob('*.ready.json'))
        if markers:
            times[folder] = len(markers), read(markers[-1])['wall_s']
        return subprocess.run([*cmd[:3], __file__, '--arm', str(time.monotonic()), *cmd[3:]], **kwargs)

    original = trial.summary

    def summarize(folder, rounds, lane, elapsed, *rest):
        # Keep the original wall clock on fresh trials. Recovery counts
        # completed segments, excluding rental downtime and abandoned work.
        if folder in times:
            done, past = times[folder]
            elapsed = past if done == len(rounds) else past + elapsed
        return original(folder, rounds, lane, elapsed, *rest)

    for arm in (lane, 'control', 'single'):
        log = root/(arm+'.log')
        if log.is_file():
            log.replace(log.with_suffix('.log.partial'))
    proxy = SimpleNamespace(check_output=subprocess.check_output, run=launch)
    with allow_folder(root), patch.object(trial, 'transfer', transfer), \
            patch.object(trial, 'evaluate_candidate', evaluate), patch.object(trial, 'summary', summarize), \
            patch.object(trial, 'subprocess', proxy):
        trial.run(args)


def main(argv):
    arm = argv[0] == '--arm'
    script = Path(argv[2] if arm else argv[0])
    if (digest(script.with_name('native.py')) != WORKER or digest(script.with_name('native_trial.py')) not in TRIALS
            or script.name != ('native.py' if arm else 'native_trial.py')):
        raise ValueError('Unknown native snapshot')
    sys.path.insert(0, str(script.resolve().parent))
    if arm:
        worker(script, argv[3:], float(argv[1]))
    else:
        run(script, argv[1:])


if __name__ == '__main__':
    main(sys.argv[1:])
