"""Cold-panel timing pilot in an isolated E379 package on one free CUDA device.

Each schedule plays the entire reference, including all frozen controls,
using a new empty cache. These are timing replays, never additional training.
"""
import hashlib
import json
import os
from pathlib import Path
import sys
from unittest.mock import patch

import panel_pair_proof as proof
import queue_panel_pair as pair


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(json.dumps(data, allow_nan=False, sort_keys=True).encode()).hexdigest()


def verify(args, specs, run):
    import profile_trial as profile

    mode = run['mode']
    root = args.directory
    path = root/(mode+'-direct')
    rows = []
    for opponent in profile.FINAL:
        n = args.games * (1 if opponent == 'hard' else 2)
        lines = [json.loads(line) for line in (path/(opponent+'.log')).read_bytes().splitlines()]
        receipt, = [r for r in lines if 'control_cache_hits' in r]
        require(receipt['control_cache_hits'] == 0 and receipt['control_games'] == n
                and receipt['challenger_games'] == 2*args.games
                and [r['arena']['games'] for r in lines if 'arena' in r] == [n, 2*args.games],
                'Expected an entirely cold panel')
        rows.extend(profile.read_rows([path/(opponent+'.jsonl')]))
    settings, _ = profile.checked(rows, args.games, 'v9-pass', pair.queue.digest(root/'scratch.pt'))
    require(settings['past'] == pair.queue.digest(args.past), 'Different frozen opponent')
    policy = pair.queue.read(root/(mode+'-priority.json'))
    require(policy == dict(panel=10 if mode == 'nice' else 0, train=0), 'Wrong process priority')
    folder = root/mode
    markers = [pair.queue.read(folder/f'{i:04d}.ready.json') for i in range(len(specs))]
    require(len({m['segment'] for m in markers}) == 1, 'Unexpected resumed worker')
    records, updates = zip(*(proof._round(folder, i, spec, m)
                             for i, (spec, m) in enumerate(zip(specs, markers, strict=True))))
    run['updates'] = list(updates)
    evidence = dict(panel=digest(rows), updates=digest(records), games=len(rows),
                    model=[m['files']['.pt'] for m in markers])
    return evidence


def child(args, kind, name):
    require(os.nice(0) == 0, 'Expected default CPU priority')
    if kind == 'panel':
        mode = name.removesuffix('-direct')
        args.control_cache = Path(str(args.directory)+'-controls-'+mode)
        require(not args.control_cache.exists(), 'References already present')
        priority = os.nice(10 if mode == 'nice' else 0)
        pair.queue.receipt(args.directory/(mode+'-priority.json'), dict(panel=priority, train=0))
    pair.child(args, kind, name)


def main(argv):
    part = argv[:2] if argv[0] in ('--train', '--panel') else []
    argv = argv[len(part):]
    args = pair.arguments(argv)
    os.environ['TRACE7_POLICY_THREADS'] = '2' if args.smoke else '6'
    sys.path.insert(0, str(args.trial.resolve().parent))
    if part:
        child(args, part[0][2:], part[1])
        return
    import native_trial as trial

    root = args.directory
    require(not root.exists(), 'Use a fresh timing workspace')
    trial.torch.set_num_threads(2)
    base = trial.schema(2, 'bun')
    specs = pair.prepare(trial, args, argv[1:], base)
    order = ('overlap', 'nice', 'serial') if root.name == 'panel-a' else ('serial', 'nice', 'overlap')
    evidence, runs = {}, {}
    for mode in order:
        # Retain the E379 coordinator clock. Only the panel child changes
        # scheduling priority, before torch, Bun or any reader thread starts.
        with patch.object(pair, '__file__', __file__):
            run = pair.schedule(args, argv, mode)
        runs[mode] = run
        evidence[mode] = verify(args, specs, run)
        require(evidence[mode] == evidence[order[0]], 'Changed reference or accepted trajectory')
        print(json.dumps(dict(verified=mode, evidence=evidence[mode])), flush=True)
    perf = pair.verify_training(trial, root, specs, base, [runs['serial'], runs['overlap']])
    trial.check_prefix(root/'overlap', root/'nice', len(specs), identical_updates=True)
    summary = {}
    for name, run in runs.items():
        kind = 'serial' if name == 'serial' else 'overlap'
        summary[name], _ = pair.panel_overlap_clock._run(run, kind, args.smoke)
    result = dict(summary=summary, runs=runs, evidence=evidence, performance=perf)
    pair.queue.receipt(root/'priority.json', result)
    print(json.dumps(dict(summary=summary), allow_nan=False), flush=True)


if __name__ == '__main__':
    main(sys.argv[1:])
