"""E698. Share a single CUDA context across two full E689 policy lanes.

From game/ run shared_trial.py .neural/shared-e698 --stage then --run.
No flag rechecks all accepted trajectories and updates on CPU. This is a
parity and timing pilot on six archived updates. Never count as learning.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import time

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
from continued_source import PARENTS, PINS, SEEDS, ROUNDS
from delivery_training import coverage
from encoder_matched import command, digest
from encoder_overlap import same
from encoder_stretch import session
from engine_release import EXE, EXE_SHA256
from native_trial import check_prefix, records
from shared_lanes import dump, train
from stream_fixture import require

ARCHIVE = Path('.neural/extended-e689')
COUNT = 3


def sample(arm):
    source = (ARCHIVE/(arm+'.json')).read_bytes()
    require(sha256(source).hexdigest() == PINS[arm], 'Wrong schedule')
    return json.dumps(dict(rounds=json.loads(source)['rounds'][:COUNT])).encode()


def stage(root):
    root.mkdir()
    for arm in 'ab':
        (root/(arm+'.json')).write_bytes(sample(arm))


def commands(root):
    require(digest(EXE) == EXE_SHA256, 'Wrong simulator')
    result = []
    for arm in 'ab':
        parent = PARENTS[arm]
        name = arm+'-graph'
        require(digest(parent['path']) == parent['checkpoint']
                and (root/(arm+'.json')).read_bytes() == sample(arm)
                and (ARCHIVE/'graph'/name/'0002.pt').is_file(), 'Missing reference')
        args = command(root, name, root/'graph'/name, seeds=SEEDS, iterations=COUNT)
        args[args.index('--checkpoint')+1] = str(parent['path'])
        args[args.index('--exe')+1] = str(EXE)
        result.append(args+['--carry-adam'])
    return result


def launch(root):
    commands(root)
    graph = root/'graph'
    graph.mkdir()
    with (graph/'gpu.csv').open('xb') as out:
        monitor = subprocess.Popen(['nvidia-smi', '-i', '0', '--format=csv,noheader,nounits', '-lms', '500',
                                    '--query-gpu=timestamp,utilization.gpu,memory.used,power.draw'], stdout=out)
        try:
            info = dict(start=time.monotonic(), unix_start=time.time(), serial=False, starts=[0, 0],
                        rounds=COUNT, fresh='graph', delivery=True, tail_release=True, early_release=True,
                        shared_context=True, timeout=780)
            dump(graph/'clock.json', info)
            start = time.monotonic()
            subprocess.run([sys.executable, '-IB', '-u', __file__, root, '--worker'],
                           check=True, timeout=info['timeout'])
            stop = time.monotonic()
            # Both logical lanes share exactly the same process lifetime.
            runs = [dict(spawn=start, finished=stop) for _ in range(2)]
            dump(graph/'finish.json', dict(runs=runs, end=stop, unix_end=time.time()))
        finally:
            if monitor.poll() is None:
                monitor.terminate()
            monitor.wait()


def verify_checkpoint(source, trial, arm, pin):
    """Normalize only the two declared workload differences, never tensor values."""
    a, b = [torch.load(p, weights_only=True, map_location='cpu') for p in (source, trial)]
    first, second = [obj['metadata']['resume'] for obj in (a, b)]
    require(first['workload_sha256'] == PINS[arm] and second['workload_sha256'] == pin
            and first['config']['iterations'] == ROUNDS and second['config']['iterations'] == COUNT,
            'Wrong schedule lengths or hashes')
    second['config']['iterations'] = ROUNDS
    second['workload_sha256'] = PINS[arm]
    same(a, b)


def report(root):
    commands(root)
    graph = root/'graph'
    require(json.loads((graph/'clock.json').read_bytes())['shared_context'] is True,
            'Expected one process')
    pins = {a: digest(root/(a+'.json')) for a in 'ab'}
    score, _ = session(root, 'graph', seeds=SEEDS, pins=pins, rounds=COUNT,
                       parents={a: p['path'] for a,p in PARENTS.items()})
    roles = []
    for slot, arm in enumerate('ab'):
        name = arm+'-graph'
        ref, test = ARCHIVE/'graph'/name, graph/name
        check_prefix(ref, test, COUNT, identical_updates=False)
        old, new = [records(f) for f in (ref, test)]
        require([r['ppo'] for r in old if 'ppo' in r][:2*COUNT] == [r['ppo'] for r in new if 'ppo' in r],
                'Different PPO metrics')
        stream = json.loads((graph/f'{slot}.streams.json').read_bytes())
        require(set(stream) == {'actor', 'ppo'} and all(n > 1 and unique == 1 for n,unique in stream.values()),
                'Wrong CUDA captures')
        coverage(test, rounds=COUNT, repairs=True)
        def routes(path):
            rows = json.loads((path/'delivery.json').read_bytes())
            return [{k: v for k, v in row.items() if k != 'guard_s'} for row in rows[:COUNT]]
        require(routes(ref) == routes(test), 'Different actor routing')
        for i in range(COUNT):
            checkpoint = f'{i:04d}.pt'
            verify_checkpoint(ref/checkpoint, test/checkpoint, arm, pins[arm])
        roles.append(stream)
    recovery = json.loads((graph/'b-graph/0002.audit.json').read_bytes())
    require(recovery['replayed'] == [176] and not recovery['disputed']
            and score['games'] == 2*COUNT*432, 'Missing reference repair or games')
    result = {k:score[k] for k in ('games','seconds','games_h','decisions','decisions_s','activity','peak_MiB')}
    return dict(**result, new_games=0, overlap_s=score['timeline']['overlap_s'], captures=roles,
                shared=json.loads((graph/'shared.json').read_bytes()))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('root', type=Path)
    modes = p.add_mutually_exclusive_group()
    for mode in ('stage', 'run', 'worker'):
        modes.add_argument('--'+mode, action='store_true')
    opts = p.parse_args()
    if opts.stage:
        stage(opts.root)
        commands(opts.root)
    elif opts.worker:
        g = opts.root/'graph'
        clock = json.loads((g/'clock.json').read_bytes())
        train(g, commands(opts.root), clock['start'] + clock['timeout'])
    else:
        if opts.run:
            with device_lock():
                launch(opts.root)
        print(json.dumps(report(opts.root), allow_nan=False))
