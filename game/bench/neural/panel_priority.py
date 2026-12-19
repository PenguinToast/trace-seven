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
    require(pair.queue.read(path/'timer.json') == {'seconds': run['panel_seconds']}, 'Wrong panel timer')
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


def summarize(runs, order, smoke):
    """Both concurrent launches use the overlap clock. Keep distinct treatment names."""
    require(tuple(runs) == order and order in (('overlap', 'nice', 'serial'), ('serial', 'nice', 'overlap')),
            'Expected all three schedules in launch order')
    summary, previous, decisions = {}, None, None
    for name, run in runs.items():
        require(run['mode'] == name, 'Changed schedule')
        kind = 'overlap' if name == 'nice' else name
        summary[name], population = pair.panel_overlap_clock._run(dict(run, mode=kind), kind, smoke)
        if previous is not None:
            require(previous['end'] <= run['start'] and previous['unix_end'] <= run['unix_start']
                    and decisions == population, 'Interleaved runs or changed decision counts')
        previous, decisions = run, population
    return summary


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
    recheck = argv[0] == '--recheck'
    if recheck:
        argv = argv[1:]
    part = argv[:2] if argv[0] in ('--train', '--panel') else []
    require(not (part and recheck), 'Cannot launch a child during verification')
    argv = argv[len(part):]
    args = pair.arguments(argv)
    os.environ['TRACE7_POLICY_THREADS'] = '2' if args.smoke else '6'
    sys.path.insert(0, str(args.trial.resolve().parent))
    if part:
        child(args, part[0][2:], part[1])
        return
    import native_trial as trial

    root = args.directory
    require(recheck or not root.exists(), 'Use a fresh timing workspace')
    trial.torch.set_num_threads(2)
    base = trial.schema(2, 'bun')
    order = ('overlap', 'nice', 'serial') if root.name == 'panel-a' else ('serial', 'nice', 'overlap')
    if recheck:
        require(pair.queue.read(root/'queue.json')['args'] == argv[1:], 'Different launch arguments')
        specs = trial.schedules(pair.queue.read(root/'workload.json'), args.iterations, args.slots)
        records = [json.loads(line) for line in Path('reports/priority.log').read_bytes().splitlines()
                   if line.startswith(b'{')]
        require(len(records) == 6, 'Missing or ambiguous timing records')
    else:
        specs = pair.prepare(trial, args, argv[1:], base)
    evidence, runs = {}, {}
    for i, mode in enumerate(order):
        # Retain the E379 coordinator clock. Only the panel child changes
        # scheduling priority, before torch, Bun or any reader thread starts.
        if recheck:
            run = records[2*i]
            require(run['mode'] == mode and 'updates' not in run, 'Unexpected schedule record')
        else:
            with patch.object(pair, '__file__', __file__):
                run = pair.schedule(args, argv, mode)
        runs[mode] = run
        evidence[mode] = verify(args, specs, run)
        require(evidence[mode] == evidence[order[0]], 'Changed reference or accepted trajectory')
        receipt = dict(verified=mode, evidence=evidence[mode])
        if recheck:
            require(records[2*i+1] == receipt, 'Archived timing evidence changed')
        print(json.dumps(receipt), flush=True)
    perf = pair.verify_training(trial, root, specs, base, [runs['serial'], runs['overlap']])
    trial.check_prefix(root/'overlap', root/'nice', len(specs), identical_updates=True)
    summary = summarize(runs, order, args.smoke)
    result = dict(summary=summary, runs=runs, evidence=evidence, performance=perf)
    if not recheck:
        pair.queue.receipt(root/'priority.json', result)
    print(json.dumps(dict(summary=summary), allow_nan=False), flush=True)


if __name__ == '__main__':
    main(sys.argv[1:])
