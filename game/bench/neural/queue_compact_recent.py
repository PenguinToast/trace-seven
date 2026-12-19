"""E383. Compare causal history attention with the ordinary compact Scratch GRU.

Each arm runs in its own process, with identical games, optimizer and update
schedule. No panel results are visible until both endpoints are committed.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_native as queue
from queue_horizon import SCRIPTS
from queue_panel_pair import prepare
from panel_pair_proof import _round
import recent_worker

PAIRS = {'recent-i': (503, ('control', 'recent')), 'recent-j': (509, ('recent', 'control'))}


def arguments(argv):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('trial', type=Path)
    p.add_argument('directory', type=Path)
    p.add_argument('--compact-recent', required=True)
    for key in ('scratch', 'past', 'exe'):
        p.add_argument('--'+key, type=Path, required=True)
    p.add_argument('--smoke', action='store_true')
    args = p.parse_args(argv)
    root = args.directory
    if (root.parent != Path('.neural') or root.resolve() != Path.cwd()/root or root.name not in PAIRS
            or args.trial.name != 'native_trial.py'
            or any(queue.digest(args.trial.with_name(f)) != sha for f, sha in SCRIPTS.items())):
        raise ValueError('Expected the E367 compact Scratch learner')
    args.training_seed, args.order = PAIRS[root.name]
    if args.compact_recent != args.order[0]+'-first':
        raise ValueError('Changed memory experiment order')
    args.control_cache = Path(str(root)+'-controls')
    args.seed, args.deals, args.runtime = root.name, root.name+'-dev', 'bun'
    args.iterations, args.slots, args.games, args.workers = (2, 2, 2, 2) if args.smoke else (32, 384, 144, 12)
    args.parallel = args.games
    return args


def train(trial, args, arm, argv, specs, schema):
    root = args.directory
    folder = root/arm
    cmd = [sys.executable, '-B', '-u', __file__, '--train', arm, *argv]
    started = time.monotonic()
    with folder.with_suffix('.log').open('wb') as out:
        process = subprocess.run(cmd, stdout=out, stderr=subprocess.STDOUT,
                                 creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
    if process.returncode:
        print(folder.with_suffix('.log').read_bytes()[-2048:].decode(errors='replace'), flush=True)
        process.check_returncode()
    commits = [queue.read(folder/f'{i:04d}.ready.json') for i in range(len(specs))]
    for i, marker in enumerate(commits):
        _round(folder, i, specs[i], marker)
    saved = queue.read(folder/'args.json')
    elapsed = commits[-1]['wall_s']
    stats = trial.summary(folder, specs, 'scratch', elapsed, run_history=True, access_links=True, current_links=True)
    _, state = trial.load(folder/f'{len(specs)-1:04d}.pt', schema, 'cpu')
    meta = state['metadata']
    if (meta['teacher_free'] is not True or meta['games'] != stats['games']
            or state['config'].get('relation_attention') != ('recent' if arm == 'recent' else None)
            or meta.get('recent_seed') != (319 if arm == 'recent' else None)
            or meta['resume']['initial_sha256'] != queue.digest(root/'scratch.pt')
            or meta['resume']['workload_sha256'] != queue.digest(root/'workload.json')):
        raise ValueError('Unexpected architecture, ancestry or training population')
    stats.update(timing_segments=len({m['segment'] for m in commits}),
                 epoch2=trial.rate_diagnostics(folder, saved, state, 3e-6, len(specs)),
                 process_and_checks_s=time.monotonic()-started)
    print(json.dumps(dict(arm=arm, games=stats['games'], wall_s=elapsed)), flush=True)
    return stats


def panel(args, name, checkpoint, expected, *, warm):
    import profile_trial as profile
    if queue.digest(checkpoint) != expected:
        raise ValueError('Uncommitted evaluation checkpoint')
    report = profile.evaluate_candidate(args, name, checkpoint, 'v9-pass')
    if report[0]['past'] != queue.digest(args.past) or queue.digest(checkpoint) != expected:
        raise ValueError('Changed evaluation checkpoint or frozen opponent')
    for rival in profile.FINAL:
        rows = [json.loads(s) for s in (args.directory/name/(rival+'.log')).read_bytes().splitlines()]
        row, = [r for r in rows if 'control_cache_hits' in r]
        controls = args.games * (1 if rival == 'hard' else 2)
        hits = row['control_cache_hits']
        if (row['challenger_games'] != 2*args.games or row['control_games'] != controls
                or hits not in (0, controls) or (warm and hits != controls)
                or [r['arena']['games'] for r in rows if 'arena' in r]
                != ([] if hits else [controls])+[2*args.games]):
            raise ValueError('Unexpected reference or challenger population')
    return report


def compare(args, argv):
    import native_trial as trial
    trial.torch.set_num_threads(2)
    root = args.directory
    base = trial.schema(2, 'bun')
    specs = prepare(trial, args, argv[1:], base)
    schema = dict(base, profile=trial.ARMS['v9-pass'])
    resumed = any(root.glob('*/*.ready.json'))
    perf = {arm: train(trial, args, arm, argv, specs, schema) for arm in args.order}
    # Only the control GRU is present in both behavior tables. The memory
    # learner also records an augmented hash with its own raw history.
    trial.check_prefix(root/'recent', root/'control', 1, identical_updates=False, standard_credit=True)
    direct = panel(args, 'direct', root/'scratch.pt', queue.read(root/'experiment.json')['initial'], warm=False)
    changes = {}
    for count in ((2, 1) if args.smoke else (32, 8, 16)):
        results = {}
        for arm in args.order:
            stem = root/arm/f'{count-1:04d}'
            expected = queue.read(stem.with_suffix('.ready.json'))['files']['.pt']
            results[arm] = panel(args, f'{arm}-{count}', stem.with_suffix('.pt'), expected, warm=True)
        changes[str(count)] = {arm: list(trial.contrast(direct, results[arm])) for arm in args.order}
        changes[str(count)]['paired'] = list(trial.contrast(results['control'], results['recent']))
    study = dict(performance=perf, resumed=resumed, changes=changes)
    queue.receipt(root/'study.json', study)
    print(json.dumps(study, allow_nan=False), flush=True)


def main(argv):
    child = argv[:2] if argv[0] == '--train' else []
    argv = argv[len(child):]
    args = arguments(argv)
    os.environ['TRACE7_POLICY_THREADS'] = '2' if args.smoke else '6'
    sys.path.insert(0, str(args.trial.resolve().parent))
    if child:
        command = recent_worker.command(args.directory, child[1], args.training_seed, args.exe, args.smoke)
        recent_worker.worker(args.trial.with_name('native.py'), command)
    else:
        compare(args, argv)


if __name__ == '__main__':
    main(sys.argv[1:])
