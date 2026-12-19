"""E428. Two fresh E398 learners on each GPU with ordered two-pass PPO."""
import argparse
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_curve as curve
import queue_native as queue


SEEDS = {'ppo-428-a': (601, 607), 'ppo-428-b': (613, 617)}
ROUNDS = 40
EXE = '.neural/progress-e424'
SIM = '42e5f1f6fcb3fb9da43ffebbe16b44d438593761d13401a45d0a59ea9e8291c5'
SCRIPTS = curve.SCRIPTS | {
    'ordered_learner.py': '1fc6132b2ab71395e85d57ffc1933d9407ae916a1a0b177ea0d0de422ad3abe5',
    'native.py': '353d235ebb84dfbb2eb60420378fa0efd2afa9142c9831e505bbee2bd3c760b2',
    'model.py': '60f628a2c4d560bf8e889cc70c0f9ad451c465c2034b1394d9418f2f002457fb',
    'resident.py': 'f1376772a0f64e97296f7b67d481b04b05da08b3d026863a6032d3d229b1e300',
    'catalogue_bags.py': '6f3e3669724ab066c6f84580c128a07db84e220808ca6439311f358b0583d566',
    'link_reduce.py': 'f31280ff33892efb82d59a7f12f3af94600ed351177e541225d1a7b7367eb4d3',
    'menu_pointer.py': '6dc23542f82319ba06ff9319989cbd025211e29e7c9fe1d0895e4ad2e90649f1',
}
WORKLOADS = {
    'ppo-428-a-0': '27eb9927add99946d0e3cccbafa55b0833a8536adae8a5a1935ef578217b1274',
    'ppo-428-a-1': 'b161debb989f09b4b4fdab1568ee78864f17b86dab4fc2d09ef6a42070082ed7',
    'ppo-428-b-0': 'a8931098e966792bbe8123368468071d63da35671e3234cc30e863dc64d39bef',
    'ppo-428-b-1': 'b9fce780d58db1c4bdd8452d27bc5a652d34f1b58c8812a5f6bcb7b3fd5d3841',
}


def arguments(argv):
    p = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    p.add_argument('trial', type=Path)
    p.add_argument('directory', type=Path)
    p.add_argument('--ordered-curve', required=True, type=int, choices=[ROUNDS])
    for key in ('scratch', 'past', 'exe'):
        p.add_argument('--'+key, type=Path, required=True)
    p.add_argument('--smoke', action='store_true')
    args = p.parse_args(argv)
    root = args.directory
    if (root.parent != Path('.neural') or root.resolve() != Path.cwd()/root or root.name not in SEEDS
            or args.trial.name != 'native_trial.py'
            or any(queue.digest(args.trial.with_name(k)) != v for k, v in SCRIPTS.items())
            or not args.smoke and (args.exe != Path(EXE) or queue.digest(args.exe) != SIM)):
        raise ValueError('Changed E428 learner, schedule or simulator')
    args.serial = False
    args.control_cache = Path(str(root)+'-controls')
    args.seed, args.deals, args.runtime = root.name, root.name+'-dev', 'bun'
    args.iterations, args.games, args.workers = (2, 2, 2) if args.smoke else (ROUNDS, 144, 12)
    args.parallel = args.games
    return args


def check_schedule(root, workloads):
    expected = {f'{root.name}-{i}': WORKLOADS[f'{root.name}-{i}'] for i in (0, 1)}
    if workloads != expected:
        raise ValueError('Changed ordered PPO workloads')


def check_coverage(root, count, verify):
    for lane in ('lane0', 'lane1'):
        for i in range(count):
            marker = queue.read(root/lane/f'{i:04d}.ready.json')
            verify(marker['log'])


def main(argv):
    setup, panels = curve.prepare, curve.evaluate

    def prepare(trial, args, options, base):
        commands, rounds, exp = setup(trial, args, options, base)
        if not args.smoke:
            check_schedule(args.directory, exp['workloads'])
        return commands, rounds, exp

    def evaluate(trial, args, initial):
        # Also check restored prefixes, even on a panels-only restart.
        from ordered_learner import verify
        check_coverage(args.directory, args.iterations, verify)
        return panels(trial, args, initial)

    # Reuse the byte-pinned E398 gates, checkpoint recovery, clocks, TS
    # referees and five panels. Each child imports its own native.py.
    with patch.multiple(curve, SEEDS=SEEDS, SCRIPTS=SCRIPTS, ROUNDS=ROUNDS,
                        arguments=arguments, prepare=prepare, evaluate=evaluate):
        curve.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
