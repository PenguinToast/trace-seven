"""E309. Alternate two independent E253 Scratch trainers on one GPU.

Run only from the disposable frozen package. The parent never imports Torch.
Both modes replay the first E and F training blocks. No weights are promoted.
"""
import argparse
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import zipfile

HERE = Path(__file__).resolve().parent
SEEDS = {'recent-e': 367, 'recent-f': 373}
ACTOR_LIMIT = .37
LEARNER_LIMIT = .56
ORDERS = {'serial-first': ('serial', 'overlap'), 'overlap-first': ('overlap', 'serial')}
TRAIN = '187181d089a4ae11a82d3ac43202d3290ac1dc9b5a0beb2329b9d8b4c14013f9'
# SHA-256 over the two original action streams, final tensor stores,
# inference graph events, both epochs of both updates, and assignments.
REFERENCE = {
    'recent-e': ('e06c32146ba88b4eb3f88e15dcb45142b0caa886121a3e506f00dbc3bc7cf050',
                 '08b137698c980ad1e7d42a8b7351e0985d17db660f44a99f0035dfa8aece43c0',
                 'd5fb7161dec1b031bdcc4305336d909c5839b8ccf11a01b4c309e873f17e0a2d',
                 'd91911c47d3ea6b22b9575f5853920e68bcdc4db2c210ee851e3dab69a20c0eb',
                 '21debd0d95ca832c692080468a5dc8d5340152e21de92ffbb210721ce6b95f0f',
                 'ccbcf9926269abb392773985a904be21348b2f242d9b4f4c73161851202d400c'),
    'recent-f': ('e1c69cc8410edf29ac721a603d6033d34e3e1bb59222538d60eb3608c9258e66',
                 '115850294a59091750a74764b58beeb90e15f9f6959f391de7a9ab0627560776',
                 'c7e377b977ba53825a8679c3737ca306321c8ebe56f8a1b61b8d4cec517be477',
                 'e42a362cf2215d3087412784aa60549481a4fb72773f32df2d30a1d5704d1df1',
                 '3af679d11a64af83282dd5e92b97040f48ae62ee19204b01556f9a6c0e3d03b2',
                 '929fc37341cec79ca28b950269f6a26672819dd4a8da036c4423e5ea8df2d726'),
}


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def digest(data):
    return sha256(json.dumps(data, sort_keys=True, allow_nan=False).encode()).hexdigest()


def evidence(path):
    """Compare typed state and ordered tensor bytes without loading checkpoint pickle."""
    with zipfile.ZipFile(path) as archive:
        names = archive.namelist()
        root, = [n.removesuffix('data.pkl') for n in names if n.endswith('/data.pkl')]
        stores = [n for n in names if n.startswith(root + 'data/')]
        require(stores and len(set(names)) == len(names) and archive.read(root + 'byteorder') == b'little',
                'Invalid checkpoint')
        h = sha256()
        for i in range(len(stores)):
            h.update(sha256(archive.read(f'{root}data/{i}')).digest())
        return [h.hexdigest(), sha256(archive.read(root + 'data.pkl')).hexdigest()]


def command(seed, output, smoke):
    args = ['ppo', '--output', str(output), '--device', 'cpu' if smoke else 'cuda',
            '--games', '4' if smoke else '1024', '--iterations', '2', '--pool', 'varied',
            '--curriculum', '0.1', '--deals', seed, '--start', '245760', '--seed', str(SEEDS[seed]),
            '--matched', '--profile', '--beliefs', '--selective', '--width', '192', '--depth', '3',
            '--workers', '1' if smoke else '16', '--parallel', '4' if smoke else '1024',
            '--batch', '1024', '--lr', '3e-05', '--entropy', '0.003', '--gae', '0.8', '--value-lambda',
            '0.95', '--kl-penalty', '0.2', '--runtime', 'bun', '--groups', '1', '--binary', '--headless',
            '--deterministic']
    if not smoke:
        args.extend(['--bf16', '--cuda-graphs'])
    return args + ['--resident', '--registration-prefix', '--bucket', '--persistent', '--ordinary-beliefs',
                   '--progress', '0.0', '--progress-start', '245760', '--fade', '253952', '--teacher-free',
                   '--checkpoint', '.neural/long-f/scratch-245760.pt', '--opponent', 'league',
                   '--past', '.neural/long-f/scratch-243712.pt']


def rendezvous(folder, tag, index):
    # Two queues in strict E0, F0, E1, F1 order. Only one actor and one PPO
    # can be active. Each trainer waits for its own full update and save.
    if index == 0:
        return
    deadline = time.monotonic() + 600
    while not (folder / f'{tag}-{index-1}').is_file():
        require(time.monotonic() < deadline, 'Prior phase did not finish')
        time.sleep(.005)


def train_block(folder, seed, overlap, smoke):
    sys.path.insert(0, str(HERE))
    import train
    import torch
    require(Path(train.__file__).resolve() == HERE / 'train.py' and
            sha256((HERE / 'train.py').read_bytes()).hexdigest() == TRAIN, 'Changed E253 trainer')
    if not smoke:
        require(torch.cuda.device_count() == 1 and '4090' in torch.cuda.get_device_name(), 'Expected one 4090')
        # No two learners run together. Reserve space for both CUDA contexts.
        torch.cuda.set_per_process_memory_fraction(ACTOR_LIMIT)
    output = folder / seed / 'weights.pt'
    original_jobs, original_report = train.rollout_jobs, train.report
    index = None
    graphs = None

    original_play = train.play

    def play(*args, **kwargs):
        nonlocal graphs
        graphs = kwargs['graphs']
        return original_play(*args, **kwargs)

    def mark(tag):
        if not smoke:
            torch.cuda.synchronize()
        original_report(phase=tag, order=index, clock=time.monotonic(),
                        reserved=0 if smoke else torch.cuda.memory_reserved())

    def begin(args, iteration, rng):
        nonlocal index
        index = iteration*2 + list(SEEDS).index(seed)
        if overlap:
            rendezvous(folder, 'collected', index)
        mark('rollout')
        return original_jobs(args, iteration, rng)

    def observe(**values):
        original_report(**values)
        if 'rollout_seconds' in values:
            if not smoke:
                # All training graph counters have already been recorded.
                # Keep captures for the second collection. Release them
                # only once there will be no more inference by this child.
                torch.cuda.synchronize()
                if index >= 2:
                    for graph in graphs.values():
                        graph.entries.clear()
                torch.cuda.empty_cache()
            mark('collected')
            if overlap:
                (folder / f'collected-{index}').touch(exist_ok=False)
                rendezvous(folder, 'saved', index)
            if not smoke:
                torch.cuda.set_per_process_memory_fraction(LEARNER_LIMIT)
            mark('learning')
        elif 'iteration_seconds' in values:
            if not smoke:
                torch.cuda.synchronize()
                torch.cuda.empty_cache()
                torch.cuda.set_per_process_memory_fraction(ACTOR_LIMIT)
            mark('saved')
            if overlap:
                (folder / f'saved-{index}').touch(exist_ok=False)
            original_report(snapshot=evidence(output))

    train.play, train.rollout_jobs, train.report = play, begin, observe
    train.main(train.arguments(command(seed, output, smoke)))


def read_run(log, seed, smoke):
    rows = [json.loads(line) for line in log.read_text('utf8').splitlines() if line.startswith('{')]
    meta, = [r for r in rows if 'teacher_free' in r]
    require(meta['teacher_free'] is True and meta['games'] == 245760 and rows[0]['prints'] == 613,
            'Changed ancestry or pool')
    timers = [r for r in rows if 'phase' in r]
    deals = [r for r in rows if 'rollout_seconds' in r]
    rollouts = [r['rollout_sha256'] for r in rows if 'rollout_sha256' in r]
    checks = [r['snapshot'] for r in rows if 'snapshot' in r]
    epochs = [r['ppo'] for r in rows if 'ppo' in r]
    expected = 4 if smoke else 1024
    require(len(timers) == 8 and len(deals) == len(rollouts) == len(checks) == 2 and len(epochs) == 4
            and all(d['completed'] == d['scheduled'] == expected for d in deals)
            and len({d['schedule'] for d in deals}) == 2 and len(set(rollouts)) == 2
            and all(epochs[j]['choices'] == epochs[j+1]['choices'] > 0 for j in [0, 2]),
            'Incomplete paired trial')
    graphs = [r['cumulative_graphs'] for r in rows if 'cumulative_graphs' in r]
    signature = dict(teacher_free=True, graphs=digest(graphs), deals=[d['schedule'] for d in deals], rollouts=rollouts, snapshots=checks,
                     metrics=digest(epochs), choices=sum(r['choices'] for r in epochs[::2]), games=2*expected)
    return dict(seed=seed, proof=signature, phases=timers, peak_mib=rows[-1]['peak_MiB'])


def check_case(result):
    runs = result['runs']
    mode = result['mode']
    require([r['seed'] for r in runs] == list(SEEDS) and mode in ('serial', 'overlap')
            and result['start'] < result['end'], 'Unrecognized scheduling trial')
    require(0 < result['unix_start'] < result['unix_end'] and abs(
        (result['unix_end'] - result['unix_start']) - (result['end'] - result['start'])) < .1,
        'Inconsistent wall and monotonic durations')
    phases = {}
    for slot, run in enumerate(runs):
        rows = run['phases']
        require(len(rows) == 8 and [r['phase'] for r in rows] == ['rollout', 'collected', 'learning', 'saved']*2
                and [r['order'] for r in rows] == [slot]*4 + [slot+2]*4
                and all(r['reserved'] >= 0 for r in rows), 'Incomplete trainer timeline')
        times = [result['start'], *[r['clock'] for r in rows], result['end']]
        require(all(math.isfinite(a) and a < b for a, b in zip(times, times[1:])), 'Invalid trainer boundaries')
        for i in range(2):
            phases[i*2+slot] = times[1+4*i:5+4*i]
    if mode == 'serial':
        require(phases[2][3] <= phases[1][0], 'Serial jobs overlapped')
    else:
        for i in range(3):
            require(phases[i][1] <= phases[i+1][0] and phases[i][3] <= phases[i+1][2],
                    'Concurrent actors or concurrent learners')
    return sum(max(0., min(a[3], b[1]) - max(a[2], b[0]))
               for a in phases.values() for b in phases.values())


def compare(results, smoke):
    require(len(results) == 2 and {r['mode'] for r in results} == {'serial', 'overlap'}
            and results[0]['end'] <= results[1]['start'], 'Expected opposing consecutive trials')
    reference = {}
    for result in results:
        overlap = check_case(result)
        require(overlap > 0 if result['mode'] == 'overlap' else overlap == 0, 'No realized phase overlap')
        for run in result['runs']:
            proof, seed = run['proof'], run['seed']
            require(reference.setdefault(seed, proof) == proof, 'Changed training trajectory or update')
            require(proof['teacher_free'] is True and proof['games'] == (8 if smoke else 2048)
                    and proof['choices'] > 0 and len(proof['snapshots']) == 2, 'Expected full Scratch updates')
            if not smoke:
                require((*proof['rollouts'], proof['snapshots'][-1][0], proof['graphs'],
                         proof['metrics'], digest(proof['deals'])) == REFERENCE[seed],
                        'Changed historical E253 actions or storage')
    return reference


def trial(root, mode, smoke):
    folder = root / mode
    folder.mkdir()
    active = []
    unix_start = time.time()
    start = time.monotonic()

    def wait_all():
        while any(p.poll() is None for p in active):
            require(all(p.returncode in (None, 0) for p in active), 'Trainer process failed')
            require(time.monotonic() < start + 1500, 'Trainer stopped making timely progress')
            time.sleep(.02)
        require(all(p.returncode == 0 for p in active), 'Trainer process failed')

    try:
        for seed in SEEDS:
            cmd = [sys.executable, '-B', '-u', str(Path(__file__).resolve()),
                   '--child', seed, '--work', str(folder)]
            if smoke:
                cmd.append('--cpu-smoke')
            with (folder / (seed + '.log')).open('xb') as log:
                active.append(subprocess.Popen(cmd, stdout=log))
            if mode == 'serial':
                wait_all()
        wait_all()
        end = time.monotonic()
        unix_end = time.time()
    finally:
        for process in active:
            if process.poll() is None:
                process.kill()
            process.wait()
    runs = [read_run(folder / (seed + '.log'), seed, smoke) for seed in SEEDS]
    return dict(mode=mode, start=start, end=end, unix_start=unix_start, unix_end=unix_end, runs=runs)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    choice = parser.add_mutually_exclusive_group(required=True)
    choice.add_argument('--order', choices=ORDERS)
    choice.add_argument('--child', choices=SEEDS)
    parser.add_argument('--work', type=Path)
    parser.add_argument('--cpu-smoke', action='store_true')
    args = parser.parse_args()
    smoke = args.cpu_smoke
    if smoke:
        os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    if args.child:
        require(args.work and args.work.name in ('serial', 'overlap'), 'Unknown phase directory')
        train_block(args.work, args.child, args.work.name == 'overlap', smoke)
        return
    results = []
    with tempfile.TemporaryDirectory(dir=Path('.neural').resolve(), prefix='timing-') as tmp:
        for mode in ORDERS[args.order]:
            result = trial(Path(tmp), mode, smoke)
            print(json.dumps(result, allow_nan=False), flush=True)
            results.append(result)
        reference = compare(results, smoke)
        print(json.dumps(dict(order=args.order, cpu_smoke=smoke, verified=digest(reference))), flush=True)


if __name__ == '__main__':
    main()
