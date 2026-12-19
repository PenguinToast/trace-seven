"""Two independent Scratch rotations with frozen rivals and audited PPO (E392)."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue
import queue_duplex
import queue_native as queue
from lagged_proof import verify_rotation
from panel_pair_proof import _recovery
from queue_compact_recent import panel
from queue_horizon import SCRIPTS

PAIRS = {'rotation-a': (521, ('control', 'older')), 'rotation-b': (523, ('older', 'control'))}
WORKER = 'eefa8669ccbb027f71b795ce3a4628401967ae78daa532871b4490d7924da531'
SIM = 'ec436033cb560eb6f5c8b5fc2d0d9b4c88f001bd1ecf0071640c2c0a842bd5b2'
WORKLOADS = {
    'rotation-a': 'd38638b195e5a7dfb6c27c37cc2401255ff754d4d8eda308133e0264e2d51081',
    'rotation-b': 'a081087dae47544d10987e1f59b6ad2072f566e7847526acca9c4afba2cab94c',
}


def arguments(argv):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('trial', type=Path)
    p.add_argument('directory', type=Path)
    p.add_argument('--rotation-order', required=True)
    for key in ('scratch', 'past', 'exe'):
        p.add_argument('--'+key, type=Path, required=True)
    p.add_argument('--smoke', action='store_true')
    args = p.parse_args(argv)
    root = args.directory
    scripts = SCRIPTS | {'native.py': WORKER}
    if (root.parent != Path('.neural') or root.resolve() != Path.cwd()/root or root.name not in PAIRS
            or args.trial.name != 'native_trial.py'
            or any(queue.digest(args.trial.with_name(k)) != v for k, v in scripts.items())
            or not args.smoke and queue.digest(args.exe) != SIM):
        raise ValueError('Changed Scratch rotation inputs')
    args.training_seed, args.order = PAIRS[root.name]
    if args.rotation_order != args.order[0]+'-first':
        raise ValueError('Changed rival order')
    args.seed, args.deals, args.runtime = root.name, root.name+'-dev', 'bun'
    args.control_cache = Path(str(root)+'-controls')
    args.iterations, args.slots, args.games, args.workers = (2, 8, 2, 2) if args.smoke else (32, 384, 144, 12)
    args.parallel = args.games
    return args


def command(args, label):
    if label not in args.order:
        raise ValueError('Unknown rotation arm')
    root = args.directory
    cmd = queue_duplex.command(root, 0, args.training_seed, args.exe, args.smoke)
    cmd[:2] = [str(root/'workload.json'), str(root/label)]
    for flag, n in [('--parallel', args.slots), ('--iterations', args.iterations)]:
        cmd[cmd.index(flag)+1] = str(n)
    cmd.remove('--overlap-credit')
    return [*cmd, '--rival-lag', '0' if label == 'control' else '8']


def prepare(trial, args, options):
    import horizon_inputs
    import numpy
    import torch

    root = args.directory
    root.mkdir(parents=True, exist_ok=True)
    info = dict(args=options, trial=SCRIPTS['native_trial.py'], worker=WORKER,
                parent=queue.digest(args.scratch), past=queue.digest(args.past), simulator=queue.digest(args.exe),
                torch=str(torch.__version__), numpy=numpy.__version__,
                device='cpu' if args.smoke else torch.cuda.get_device_name())
    if not any(root.iterdir()):
        queue.receipt(root/'queue.json', info)
    if queue.read(root/'queue.json') != info:
        raise ValueError('Changed rotation queue')
    base = trial.schema(2, 'bun')
    preserve = queue_duplex.preserve
    anchor = preserve(root/'scratch.pt', lambda p: horizon_inputs.transfer(
        args.scratch, p, base, trial.ARMS['v9-pass'], True))
    argv = [*trial.sim_command('bun')[:-1], trial.SCRIPT.with_name('policy_probe.ts'), '--seed', args.seed,
            '--rounds', str(args.iterations), '--shards', '1', '--shard', '0']
    # Always check all 613 prints before selecting eight distinct CPU deals.
    raw, specs = trial.registration_rounds(subprocess.check_output(argv),
                                          argparse.Namespace(**dict(vars(args), smoke=False)), base['cardIds'])
    if any(s['games'] != 432 for s in specs):
        raise ValueError('Changed full registration schedule')
    if args.smoke:
        for s in specs:
            s.update(games=8, pairs=s['pairs'][::54])
        raw = json.dumps(dict(rounds=specs)).encode()
    workload = preserve(root/'workload.json', lambda p: p.write_bytes(raw))
    if not args.smoke and workload != WORKLOADS[args.seed]:
        raise ValueError('Changed rotations')
    exp = dict(parent=info['parent'], initial=anchor, workload=workload, seed=args.training_seed,
               profile='v9-pass', teacher_free=True, order=list(args.order))
    preserve(root/'experiment.json', lambda p: p.write_bytes(json.dumps(exp).encode()))
    return specs, dict(base, profile=trial.ARMS['v9-pass'])


def verify_files(folder, i, spec, marker, evidence):
    from native_audit import _can_replace

    prefix = folder/f'{i:04d}'
    files = queue.artifacts(folder, i)
    files['args.json'] = queue.digest(folder/'args.json')
    snapshot = queue.read(prefix.with_suffix('.json'))
    expected = dict(spec, forced_passes=True, live_ice=True, subroutines=True, captions=True,
                    access_links=True, current_links=True, run_history=True, mode='policy', warmup=0)
    choices = queue.read(prefix.with_suffix('.choices.json'))
    audit = queue.read(prefix.with_suffix('.audit.json'))
    _recovery(prefix, snapshot, choices, audit, files)
    checked = audit.pop('checked')
    n = spec['games']
    log = marker['log']
    update = log[-4]
    if (snapshot != expected or files != marker['files'] or log[0] != dict(audit, verified=n)
            or len(checked) != n or len(choices) != n
            or not all(_can_replace(j, row) and 'mismatch' not in row and isinstance(tape, list)
                       and len(tape) == row['steps']-row['passes']
                       and all(type(x) is int and x >= 0 for x in tape)
                       for j, (row, tape) in enumerate(zip(checked, choices, strict=True)))
            or update['forced_passes'] != sum(r['passes'] for r in checked)
            or update['corp_wins'] != sum(r['winner'] == 'corp' for r in checked)
            or evidence['rows']+evidence['all_decisions']-evidence['decisions'] > sum(map(len, choices))):
        raise ValueError('Changed audit, learner exposure or committed files')


def validate(trial, args, label, specs, schema):
    root = args.directory
    folder = root/label
    initial = queue.digest(root/'scratch.pt')
    identity = dict(args=command(args, label), worker=WORKER, torch=queue.read(root/'queue.json')['torch'],
                    experiment=queue.digest(root/'experiment.json'), workload=queue.digest(root/'workload.json'),
                    initial=initial)
    commits, prior, verified = [], [], []
    for i, spec in enumerate(specs):
        marker = queue.read(folder/f'{i:04d}.ready.json')
        if marker['identity'] != identity:
            raise ValueError('Changed worker, seed, parent or rotation recipe')
        row = verify_rotation(label, i, args.training_seed, spec['games'], initial, prior, marker['log'])
        verify_files(folder, i, spec, marker, row)
        prior.append(marker['files']['.pt'])
        commits.append(marker)
        verified.append(row)
    if [r for r in trial.records(folder) if set(r) != {'arena'}] != [r for m in commits for r in m['log']]:
        raise ValueError('Changed worker log')
    saved = queue.read(folder/'args.json')
    stats = trial.summary(folder, specs, 'scratch', commits[-1]['wall_s'],
                          run_history=True, access_links=True, current_links=True)
    _, state = trial.load(folder/f'{len(specs)-1:04d}.pt', schema, 'cpu')
    meta = state['metadata']
    if (saved['seed'] != args.training_seed or saved['rival_lag'] != meta['rival_lag']
            or meta['teacher_free'] is not True or meta['games'] != stats['games']
            or meta['rival_lag'] != (0 if label == 'control' else 8)
            or meta['rival_sha256'] != verified[-1]['rival_sha256']
            or state['config'].get('relation_attention')):
        raise ValueError('Incorrect endpoint ancestry')
    stats.update(timing_segments=len({m['segment'] for m in commits}),
                 epoch2=trial.rate_diagnostics(folder, saved, state, 3e-6, len(specs)),
                 all_decisions=sum(r['all_decisions'] for r in verified),
                 rows=sum(r['rows'] for r in verified), peak_MiB=max(m['log'][-1]['peak_MiB'] for m in commits))
    return stats, verified[0]


def check_first(trial, root, first):
    import torch
    trial.check_prefix(root/'control', root/'older', 1, identical_updates=False)
    if first['control'] != first['older']:
        raise ValueError('Changed opening behavior')
    a, b = [queue.read(root/k/'0000.ready.json') for k in ('control', 'older')]
    if a['log'][-3:-1] != b['log'][-3:-1] or any(a[k] != b[k] for k in ('cpu', 'cuda', 'shuffle')):
        raise ValueError('Changed initial optimizer or RNG')
    # Lags intentionally differ in checkpoint metadata.
    from lagged_trial import same
    left, right = (torch.load(root/k/'0000.pt', map_location='cpu', weights_only=True)
                   for k in ('control', 'older'))
    if not all(same(left[k], right[k]) for k in ('model', 'optimizer')):
        raise ValueError('Unmatched initial model or AdamW')


def checkpoint(args, name):
    root = args.directory
    if name == 'direct':
        return root/'scratch.pt', queue.read(root/'experiment.json')['initial']
    arm, count = name.split('-')
    if arm not in args.order or count not in (str(args.iterations), str(args.iterations//2)):
        raise ValueError('Unknown rotation panel')
    stem = root/arm/f'{int(count)-1:04d}'
    return stem.with_suffix('.pt'), queue.read(stem.with_suffix('.ready.json'))['files']['.pt']


def child(args, kind, name):
    import torch
    if not args.smoke:
        torch.cuda.set_per_process_memory_fraction(.80 if kind == 'train' else .13)
    if kind == 'train':
        queue_catalogue.worker(args.trial.with_name('native.py'), command(args, name), time.monotonic())
    else:
        torch.set_num_threads(2)
        panel(args, name, *checkpoint(args, name), warm=name != 'direct')


def run_pair(args, argv, label, name, *, resumed):
    """Wait for an actual two-policy update before admitting a panel.

    One panel child at a time owns the cache. Evaluation receives a fixed
    parent or a previous arm's committed endpoint. Training never reads it.
    """
    root = args.directory
    logs = root/'logs'
    logs.mkdir(exist_ok=True)
    record = dict(panel_name=name, arm=label, unix_start=time.time(), start=time.monotonic())
    children = {}

    def launch(kind, value):
        path = (root if kind == 'train' else logs)/(value+'.log')
        cmd = [sys.executable, '-B', '-u', __file__, '--'+kind, value, *argv]
        # Rust writes recoverable replay diagnostics to inherited stderr.
        # Only stdout belongs in the JSONL stream read by trial.records().
        with path.open('wb') as output, (logs/(value+'.stderr.log')).open('ab') as errors:
            record[kind] = [time.monotonic()]
            children[kind] = subprocess.Popen(cmd, stdout=output, stderr=errors,
                                              creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))

    def done(kind):
        p = children[kind]
        if p.poll() is None:
            return False
        if len(record[kind]) == 1:
            record[kind].append(time.monotonic())
        return True

    if label:
        launch('train', label)
    try:
        if label:
            first = root/label/'0000.ready.json'
            while not first.exists() and not done('train'):
                time.sleep(.1)
            if first.exists():
                peak = queue.read(first)['log'][-1]['peak_MiB']
                record['first_peak_MiB'] = peak
                # Preserve headroom for later boards. On restart the first
                # marker might belong to another machine or process.
                if resumed or peak > 16_384:
                    children['train'].wait()
                    done('train')
            if not first.exists() and children['train'].returncode == 0:
                raise ValueError('Trainer finished without a single committed update')
        if not label or not done('train') or children['train'].returncode == 0:
            launch('panel', name)
        pending = set(children)
        while pending:
            pending = {k for k in pending if not done(k)}
            if pending:
                time.sleep(.1)
    finally:
        for process in children.values():
            process.wait()
    for kind, process in children.items():
        if process.returncode:
            path = root/(label+'.log') if kind == 'train' else logs/(name+'.log')
            for source in (path, logs/(path.stem+'.stderr.log')):
                with source.open('rb') as f:
                    f.seek(max(0, source.stat().st_size-2048))
                    print(source, f.read().decode(errors='replace'), file=sys.stderr, flush=True)
            raise RuntimeError(f'Failed {kind} child, exit {process.returncode}')
    record.update(end=time.monotonic(), unix_end=time.time())
    print(json.dumps(record), flush=True)
    return record


def read_panel(args, name):
    import profile_trial as profile
    path, expected = checkpoint(args, name)
    if queue.digest(path) != expected:
        raise ValueError('Changed candidate after evaluation')
    rows = profile.read_rows([args.directory/name/(k+'.jsonl') for k in profile.FINAL])
    return profile.checked(rows, args.games, 'v9-pass', expected)


def compare(args, argv):
    import native_trial as trial
    trial.torch.set_num_threads(2)
    root = args.directory
    specs, schema = prepare(trial, args, argv[1:])
    resumed = any(root.glob('*/*.ready.json'))
    end, mid = args.iterations, args.iterations//2
    times, perf, opening = [], {}, {}
    first, last = args.order
    for label, fixed in ((first, 'direct'), (last, f'{first}-{end}')):
        times.append(run_pair(args, argv, label, fixed, resumed=resumed))
        perf[label], opening[label] = validate(trial, args, label, specs, schema)
    check_first(trial, root, opening)
    # Only read comparisons after both endpoints and the common prefix pass.
    for name in (f'{last}-{end}', f'{first}-{mid}', f'{last}-{mid}'):
        times.append(run_pair(args, argv, None, name, resumed=resumed))
    direct = read_panel(args, 'direct')
    changes = {}
    for count in (mid, end):
        arms = {k: read_panel(args, f'{k}-{count}') for k in args.order}
        changes[str(count)] = {k: list(trial.contrast(direct, p)) for k, p in arms.items()}
        changes[str(count)]['paired'] = list(trial.contrast(arms['control'], arms['older']))
    study = dict(performance=perf, resumed=resumed, changes=changes, runs=times, opening=opening[first])
    queue.receipt(root/'study.json', study)
    print(json.dumps(study, allow_nan=False), flush=True)


def main(argv):
    part = argv[:2] if argv[0] in ('--train', '--panel') else []
    argv = argv[len(part):]
    args = arguments(argv)
    os.environ['TRACE7_POLICY_THREADS'] = '2' if args.smoke else '6'
    sys.path.insert(0, str(args.trial.resolve().parent))
    if part:
        child(args, part[0][2:], part[1])
    else:
        compare(args, argv)


if __name__ == '__main__':
    main(sys.argv[1:])
