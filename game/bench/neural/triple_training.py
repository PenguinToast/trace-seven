"""E676. Three independent on-policy learners on one local RTX 4090.

Run triple_training.py NEW --stage, then NEW --run --arm a and --arm b
separately. Omit --run to read the existing arm. Treat each as a matched
KL comparison and a hardware pilot. Never pool the arms as independent
evidence for a single policy. Pass --seat-critic on all invocations
for E682, the three remaining cells of a two-seat comparison using
the existing E676 full-share control.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
from statistics import mean
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_exchange as exchange
import delivery_training
import encoder_matched as training
import encoder_overlap
import encoder_stretch
from native_trial import check_prefix
from stream_fixture import require
import triple_gate


PINS = dict(a='b06a157ff6946b8fc7835b3f9de13727cd1ae09d982c02311e90c7e60a9b44f8',
            b='cf43a48d734e05ddd77ba0ebc95fe8e4894bceb19bb3d32809a4121f50ba51fd')
SEEDS = dict(a=997, b=1009)
PENALTY = dict(control=.2, low=.1, high=.4)
ORDER = dict(a=['low', 'control', 'high'], b=['high', 'low', 'control'])
ROUNDS = 8
REFERENCE = Path('.neural/triple-e676')
SHARES = dict(corp=[.25, 1.], runner=[1., .25], both=[.25, .25])
SEAT_ORDER = dict(a=['corp', 'both', 'runner'], b=['runner', 'corp', 'both'])


def settings(arm, seat):
    if seat:
        encoder_stretch.check_workloads(REFERENCE, pins=PINS)
        return SEAT_ORDER[arm], {name: .2 for name in SHARES}
    return ORDER[arm], PENALTY


def stage(root):
    data = exchange.schedule(triple=True)
    require({k: sha256(v).hexdigest() for k, v in data.items()} == PINS, 'Changed schedule')
    root.mkdir()
    for arm, raw in data.items():
        (root/(arm+'.json')).write_bytes(raw)
    encoder_stretch.check_workloads(root, pins=PINS)


def folder(root, arm, name):
    return root/name/(arm+'-graph')


def command(root, arm, name):
    target = folder(root, arm, name)
    if name in SHARES:
        argv = training.command(root, target.name, target, seeds=SEEDS, iterations=ROUNDS)
        return argv + ['--seat-critic', *map(str, SHARES[name])]
    return training.command(root, target.name, target, seeds=SEEDS, iterations=ROUNDS, kl=PENALTY[name])


def child(root, arm, slot, *, seat=False):
    import native
    import torch
    from capture_streams import streams

    encoder_stretch.check_workloads(root, pins=PINS)
    path = root/arm
    info = json.loads((path/'clock.json').read_bytes())
    order, penalty = settings(arm, seat)
    name = order[slot]
    require(info['order'] == order and torch.cuda.device_count() == 1
            and '4090' in torch.cuda.get_device_name(), 'Wrong worker or device')
    gate = triple_gate.Gate(path, slot, info['start']+900, torch.cuda)
    args = native.arguments(command(root, arm, name))
    require(args.kl_penalty == penalty[name] and args.epochs == 2 and args.entropy == .003
            and getattr(args, 'seat_critic', None) == SHARES.get(name),
            'Wrong learner settings')
    with streams() as ids:
        encoder_overlap.train_child(path, slot, info, args, folder(root, arm, name), gate, stride=3)
    with (path/f'{slot}.streams.json').open('x') as f:
        json.dump({role: [len(calls), len(set(calls))] for role, calls in ids.items()}, f)


def run(root, arm, *, seat=False):
    order, penalty = settings(arm, seat)
    encoder_stretch.check_workloads(root, pins=PINS)
    path = root/arm
    require(not path.exists() and all(not folder(root, arm, name).exists() for name in penalty),
            'Refusing to repeat a started arm')
    path.mkdir()
    for name in penalty:
        (root/name).mkdir(exist_ok=True)
    workers, runs = [], []
    with (path/'gpu.csv').open('xb') as samples:
        monitor = subprocess.Popen(['nvidia-smi', '-i', '0', '--format=csv,noheader,nounits', '-lms', '500',
                                    '--query-gpu=timestamp,utilization.gpu,memory.used,power.draw'], stdout=samples)
        try:
            info = dict(start=time.monotonic(), order=order, rounds=ROUNDS, fresh='graph',
                        early_release=True, tail_release=True, delivery=True)
            (path/'clock.json').write_text(json.dumps(info))
            for slot, name in enumerate(order):
                with folder(root, arm, name).with_suffix('.log').open('xb') as out:
                    cmd = [sys.executable, '-IB', __file__, root, '--arm', arm, '--slot', str(slot)]
                    if seat:
                        cmd.append('--seat-critic')
                    runs.append(dict(spawn=time.monotonic()))
                    workers.append(subprocess.Popen(cmd, stdout=out))
            while any('end' not in r for r in runs):
                for worker, row in zip(workers, runs, strict=True):
                    code = worker.poll()
                    require(code in (None, 0), 'Triple worker failed')
                    if code == 0:
                        row.setdefault('end', time.monotonic())
                require(time.monotonic() < info['start']+900, 'Local triple pilot expired')
                time.sleep(.02)
            end = time.monotonic()
        finally:
            for worker in [*workers, monitor]:
                if worker.poll() is None:
                    worker.terminate()
                worker.wait()
    (path/'finish.json').write_text(json.dumps(dict(runs=runs, end=end)))


def reference(arm):
    """Check only the shared control. The other KL treatments are unrelated."""
    path = REFERENCE/arm
    saved = json.loads((REFERENCE/(arm+'.log')).read_bytes())['learners']['control']
    stats, opening, recipe = training.result(
        folder(REFERENCE, arm, 'control'), seeds=SEEDS, workload=PINS, iterations=ROUNDS,
        concurrent_s=saved['wall_s'], gpu_csv=path/'gpu.csv')
    require(all(saved[k] == v for k, v in stats.items()) and recipe.pop('kl_penalty') == .2,
            'Changed E676 control')
    recipe.pop('workload')
    return opening, recipe


def report(root, arm, *, seat=False):
    order, penalty = settings(arm, seat)
    encoder_stretch.check_workloads(root, pins=PINS)
    path = root/arm
    start = json.loads((path/'clock.json').read_bytes())
    finish = json.loads((path/'finish.json').read_bytes())
    timing = triple_gate.validate(path, ROUNDS)
    seconds = finish['end']-start['start']
    require(0 < timing['seconds'] < seconds and start['order'] == order
            and len(finish['runs']) == 3, 'Invalid wall clock')
    stats, recipes = {}, []
    for slot, name in enumerate(order):
        dest = folder(root, arm, name)
        run = finish['runs'][slot]
        require(start['start'] <= run['spawn'] <= timing['windows'][slot]['rollout']
                < timing['windows'][-3+slot]['saved'] <= run['end'] <= finish['end'], 'Invalid worker clock')
        result, opening, opts = training.result(
            dest, seeds=SEEDS, workload=PINS, iterations=ROUNDS, concurrent_s=run['end']-run['spawn'],
            kl=penalty[name], gpu_csv=path/'gpu.csv', seat_critic=SHARES.get(name))
        require(opts.pop('kl_penalty') == penalty[name] and not opts.get('pair_gradients')
                and opts.pop('seat_critic', None) == SHARES.get(name), 'Wrong treatment')
        if seat:
            opts.pop('workload')  # The pinned workload is copied to a different root.
        recipes.append((opening, opts))
        result['delivery'] = delivery_training.coverage(dest, rounds=ROUNDS, repairs=True)
        streams = json.loads((path/f'{slot}.streams.json').read_bytes())
        require(set(streams) == {'actor', 'ppo'} and all(n > 1 and count == 1 for n, count in streams.values()),
                'Missing capture reuse')
        result['streams'] = streams
        if name != 'control':
            check_prefix(folder(REFERENCE if seat else root, arm, 'control'), dest, 1, identical_updates=False)
        stats[name] = result
    require(recipes[0] == recipes[1] == recipes[2], 'Different opening shuffle or unrelated setting')
    if seat:
        require(recipes[0] == reference(arm), 'Changed control recipe or opening shuffle')
    samples = [s.split(',') for s in (path/'gpu.csv').read_text().splitlines() if s]
    games, decisions = (sum(v[key] for v in stats.values()) for key in ('games', 'decisions'))
    return dict(arm=arm, seconds=seconds, games=games, games_h=games*3600/seconds, decisions=decisions,
                decisions_s=decisions/seconds, activity=mean(float(s[1]) for s in samples),
                peak_MiB=max(int(s[2]) for s in samples), samples=len(samples), timing=timing, learners=stats)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('--arm', choices='ab')
    parser.add_argument('--seat-critic', action='store_true')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--stage', action='store_true')
    mode.add_argument('--run', action='store_true')
    mode.add_argument('--slot', type=int, choices=range(3))
    args = parser.parse_args()
    if args.stage:
        stage(args.root)
        print(json.dumps(PINS))
    elif not args.arm:
        parser.error('Specify a parent with --arm')
    elif args.slot is not None:
        child(args.root, args.arm, args.slot, seat=args.seat_critic)
    else:
        if args.run:
            with exchange.device_lock():
                run(args.root, args.arm, seat=args.seat_critic)
        print(json.dumps(report(args.root, args.arm, seat=args.seat_critic), allow_nan=False))
