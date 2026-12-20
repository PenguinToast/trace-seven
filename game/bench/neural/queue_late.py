"""E834. Start the ordered E449 curves from the two compact E832 parents.

Each job gets its own output paths, receipts and window identity. Only the
chance streams, optimizer seeds and development deals use the E449 names.
The sealed learner creates AdamW on entry and restores it on a real restart.
"""
from functools import partial
from hashlib import sha256
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import queue_window_curve as window
from queue_window_curve import EXE, ROUNDS, SIM, SCRIPTS, curve, queue


CONTROLS = {'late-a': 'window-a', 'late-b': 'window-b'}
SEEDS = {name: window.SEEDS[old] for name, old in CONTROLS.items()}
DEALS = {name: old+'-dev' for name, old in CONTROLS.items()}
WORKLOADS = {f'{name}-{i}': window.WORKLOADS[f'{old}-{i}']
             for name, old in CONTROLS.items() for i in (0, 1)}
SCRATCH = {name: f'.neural/study/{name}/parent.pt' for name in CONTROLS}
PARENTS = {
    'late-a': '1995d022f1548f1c5190ec69ccf1065ed1ace199b9ea19385b8d78d7029a6208',
    'late-b': 'e401ca19dd956c383c2bad7cdd3853a334d45d9a9de2bd395a857feb53bbe07a',
}
PAST = '.neural/long-d/horizon-past.pt'
PAST_SHA = '0b732a7a920840653e977a30841ddc324bcd57efba395a6b07f01dea85b8a32b'


def job(argv):
    with patch.object(window, 'SEEDS', SEEDS):
        request = window.job(argv)
    require(argv[5] == SCRATCH[request['name']] and argv[7] == PAST,
            'Expected the assigned E832 parent and frozen E449 Past')
    return request


def arguments(argv):
    name = job(argv)['name']
    with patch.object(window, 'SEEDS', SEEDS):
        args = window.arguments(argv)
    require(queue.digest(regular(args.scratch)) == PARENTS[name]
            and queue.digest(regular(args.past)) == PAST_SHA, 'Changed E832 parent or Past')
    args.seed, args.deals = CONTROLS[name], DEALS[name]
    return args


def stage(name, source, dest, base, profile, teacher_free):
    """Use the original compact bytes under queue_duplex.preserve on every launch."""
    require(source == Path(SCRATCH[name]) and dest == Path('.neural')/name/'scratch.partial'
            and not dest.is_symlink() and base['version'] == 2
            and profile == 'manual-compact-9-pass' and teacher_free is True,
            'Expected an E832 compact Scratch start')
    raw = regular(source).read_bytes()
    require(sha256(raw).hexdigest() == PARENTS[name], 'Changed E832 compact bytes')
    dest.write_bytes(raw)


def prepare(original, trial, args, options, base):
    """Use the original deal namespace in both the generator and schedule validator."""
    import horizon_inputs
    name = args.directory.name
    generate = curve.driver.subprocess.check_output
    config = curve.driver.SimpleNamespace  # Includes E449's four-update smoke override.
    requests = []

    def settings(**kw):
        label = f'{name}-{len(requests)}'
        require(len(requests) < 2 and kw['seed'] == label and kw['deals'] == label+'-dev',
                'Unexpected late schedule assignment')
        return config(**dict(kw, seed=f'{CONTROLS[name]}-{len(requests)}', deals=args.deals))

    def deals(cmd):
        pos = cmd.index('--seed')+1
        require(len(requests) < 2 and cmd[pos] == f'{name}-{len(requests)}',
                'Unexpected late generator seed')
        seed = f'{CONTROLS[name]}-{len(requests)}'
        requests.append(seed)
        return generate([*cmd[:pos], seed, *cmd[pos+1:]])

    with (patch.object(horizon_inputs, 'transfer', partial(stage, name)),
          patch.multiple(curve.driver, SimpleNamespace=settings,
                         subprocess=SimpleNamespace(check_output=deals))):
        commands, rounds, exp = original(trial, args, options, base)
    require(len(requests) == 2 and exp['parent'] == exp['initial'] == PARENTS[name]
            and exp['seeds'] == list(SEEDS[name]) and exp['teacher_free'] is True,
            'Changed late training inputs')
    # queue_ordered_curve also verifies both workload digests before starting the workers.
    return commands, rounds, exp


def check_age(folder, count, state):
    """The full-model age must never contribute to these optimizer steps."""
    from ordered_learner import verify
    steps = 0
    for i in range(count):
        log = queue.read(folder/f'{i:04d}.ready.json')['log']
        steps += sum(p['backward'] for p in verify(log)['passes'])
    slots = state['optimizer']['state']
    require(slots and all(s['step'].item() == steps for s in slots.values()),
            'Expected fresh AdamW and exactly the committed PPO updates')


def summarize(original, trial, root, specs, base, run):
    diagnostics = trial.rate_diagnostics

    def checked(folder, saved, state, rate, count):
        check_age(folder, count, state)
        return diagnostics(folder, saved, state, rate, count)

    with patch.object(trial, 'rate_diagnostics', checked):
        return original(trial, root, specs, base, run)


def main(argv):
    args = arguments(argv)
    # Leave job hashing, sparse resume verification, worker commands, independent
    # replay and all five evaluation panels on their original E449 paths.
    with (patch.multiple(window, SEEDS=SEEDS, WORKLOADS=WORKLOADS, arguments=lambda _: args),
          patch.object(curve, 'prepare', partial(prepare, curve.prepare)),
          patch.object(curve.driver, 'summarize', partial(summarize, curve.driver.summarize))):
        window.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
