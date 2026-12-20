"""E734. Compare exposure-weighted and uniform play exploration to E726.

From game/ use --stage once, --check to inspect, --train offer then
--train common, and --report for all three. Never restart the control.
"""
import argparse
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continued_training as training
import native
from play_prior import PlayPrior
import runner_trial
from stream_fixture import require

BASE = Path('.neural/offer-e734')
MODES = ('offer', 'common')


def config(mode):
    require(mode == 'control' or mode in MODES, 'Unknown play treatment')
    base = runner_trial.config('control')
    return base if mode == 'control' else dict(base, play_prior=mode)


def folder(mode):
    return (runner_trial.BASE if mode == 'control' else BASE)/mode


def stage():
    training.check(folder('control'), config('control'))
    BASE.mkdir()
    for mode in MODES:
        folder(mode).mkdir()
        for arm in 'ab':
            with (folder(mode)/(arm+'.json')).open('xb') as out:
                out.write((folder('control')/(arm+'.json')).read_bytes())


def recipe(opts):
    return {k: v for k, v in opts.items() if k not in ('output', 'workload', 'play_prior')}


def check():
    protocol = runner_trial.check()
    offsets = {}
    for slot, arm in enumerate('ab'):
        recipes = []
        schema = torch.load(runner_trial.plan().parents[arm], map_location='cpu', weights_only=True)['schema']
        for mode in ('control', *MODES):
            root = folder(mode)
            command = training.command(root, slot, root/'graph'/(arm+'-graph'), config(mode))
            opts = vars(native.arguments(command))
            require(opts.get('play_prior') == config(mode).get('play_prior'), 'Incorrect play treatment')
            recipes.append(recipe(opts))
            if mode in MODES:
                digest = PlayPrior(schema, mode, 'cpu').digest()
                require(offsets.setdefault(mode, digest) == digest, 'Mismatched title ordering')
        require(recipes[0] == recipes[1] == recipes[2], 'Unmatched commands')
    require(offsets['offer'] != offsets['common'], 'Identical play offsets')
    return dict(protocol, offsets=offsets)


def report():
    # Exploration changes actions starting at rollout zero. Pair openings
    # and initial optimizer state, never assume a shared trajectory length.
    runs, details = {}, {}
    for mode in ('control', *MODES):
        runs[mode], details[mode] = training.report(folder(mode), config(mode))
    for arm in 'ab':
        recipes = [recipe(detail[arm][2]) for detail in details.values()]
        require(recipes[0] == recipes[1] == recipes[2], 'Changed training settings')
        for index in (0, -1):
            require(len({run['learners'][arm]['checkpoints'][index] for run in runs.values()}) == 3,
                    'Repeated treatment checkpoint')
    return runs


def main():
    p = argparse.ArgumentParser(description=__doc__)
    task = p.add_mutually_exclusive_group(required=True)
    task.add_argument('--stage', action='store_true')
    task.add_argument('--check', action='store_true')
    task.add_argument('--train', choices=MODES)
    task.add_argument('--verify', choices=MODES, help='Read one completed arm without launching anything')
    task.add_argument('--report', action='store_true')
    args = p.parse_args()
    if args.stage:
        stage()
    protocol = check()
    if args.stage or args.check:
        return protocol
    if args.verify:
        return training.report(folder(args.verify), config(args.verify))[0]
    if args.train:
        root = folder(args.train)
        require(not (root/'graph').exists(), 'Existing training output')
        training.train(root, config(args.train))
        return training.report(root, config(args.train))[0]
    return report()


if __name__ == '__main__':
    print(json.dumps(main(), allow_nan=False))
