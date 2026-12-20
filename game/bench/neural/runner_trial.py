"""E726. Delay the actor bootstrap on the Runner seat only.

From game/ run --stage once, then --train control followed by --train runner.
Use --check without a GPU, or --report to verify both completed histories.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continued_training as training
import native
from span_cross import ADAM_STEPS, ENDPOINTS
from stream_fixture import require

BASE = Path('.neural/runner-e726')
SOURCES = dict(a='a1', b='b0')
PINS = dict(a='41489b07edaf03e0d33e7a775f6a0bc15bc08e2ef4411f4c274e414af162951c',
            b='f2d450005a1b5b69ca08ee22155768f8bd6433e02c3f137c51f0a72552adb6d7')
EXE = Path('.neural/engine-e725/trace7-sim.exe')
EXE_SHA = '2456dd43957e0d7fc024617a1a8b41320d4b974a66a0f3dbd1ace70f5f6431ed'
MODES = ('control', 'runner')


def plan():
    return training.Schedule(24, dict(a=1151, b=1153), PINS,
                             {a: Path('.neural/cross-e651')/(k+'.pt') for a, k in SOURCES.items()},
                             {a: ENDPOINTS[k] for a, k in SOURCES.items()},
                             {a: ADAM_STEPS[k] for a, k in SOURCES.items()}, EXE, EXE_SHA)


def config(mode):
    require(mode in MODES, 'Unknown credit comparison')
    return dict(runner_trial=True, dispatch=False, two_step=mode == 'runner')


def stage():
    # Generate each deal set just once. Only the treatment flag changes.
    BASE.mkdir()
    training.stage(BASE/'control', config('control'))
    (BASE/'runner').mkdir()
    for arm in 'ab':
        with (BASE/'runner'/(arm+'.json')).open('xb') as out:
            out.write((BASE/'control'/(arm+'.json')).read_bytes())


def check():
    spec = plan()
    for slot, arm in enumerate('ab'):
        recipes = []
        for mode in MODES:
            root = BASE/mode
            opts = native.arguments(training.command(root, slot, root/'graph'/(arm+'-graph'), config(mode)))
            require(opts.carry_adam and opts.checkpoint == spec.parents[arm] and opts.exe == spec.exe
                    and opts.seed == spec.seeds[arm] and opts.iterations == spec.rounds and opts.epochs == 2
                    and training.matches_credit(vars(opts), config(mode)), 'Wrong paired command')
            recipes.append({k: v for k, v in vars(opts).items() if k not in ('output', 'workload', 'two_step_credit')})
        require(recipes[0] == recipes[1], 'Unmatched training flags')
    return dict(rounds=spec.rounds, parents=spec.fingerprints, ages=spec.ages,
                simulator=spec.exe_sha256, deals=spec.pins, seeds=spec.seeds)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    task = p.add_mutually_exclusive_group(required=True)
    task.add_argument('--stage', action='store_true')
    task.add_argument('--check', action='store_true')
    task.add_argument('--train', choices=MODES)
    task.add_argument('--report', choices=MODES)
    args = p.parse_args()
    if args.stage:
        stage()
    protocol = check()
    if args.stage or args.check:
        return protocol
    mode = args.train or args.report
    if args.train:
        require(not (BASE/mode/'graph').exists(), 'Existing training output')
        training.train(BASE/mode, config(mode))
    if mode == 'control':
        return training.report(BASE/mode, config(mode))[0]
    return training.compare(BASE/'control', BASE/'runner', config(mode))


if __name__ == '__main__':
    print(json.dumps(main(), allow_nan=False))
