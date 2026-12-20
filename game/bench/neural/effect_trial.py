"""E756. Use one of two later Runner observations as the mechanics label.

From game/ run --stage once, --train first and --train second. Use --verify
for one existing result or --report for all three including the E726 control.
"""
import argparse
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continued_training as training
import native
import runner_trial
from stream_fixture import require


BASE = Path('.neural/effects-e756')
CONTROL = runner_trial.BASE/'control'
MODES = ('first', 'second')
ORDINARY = runner_trial.config('control')


def config(mode):
    require(mode in MODES, 'Unknown mechanics target')
    return dict(ORDINARY, runner_effects=mode)


def stage():
    training.check(CONTROL, ORDINARY)
    BASE.mkdir()
    for mode in MODES:
        root = BASE/mode
        root.mkdir()
        for arm in 'ab':
            with (root/(arm+'.json')).open('xb') as out:
                out.write((CONTROL/(arm+'.json')).read_bytes())


def recipe(opts):
    return {k: v for k, v in opts.items() if k not in ('output', 'workload', 'runner_effects')}


def check():
    protocol = runner_trial.check()
    for slot, arm in enumerate('ab'):
        def options(root, setup):
            cmd = training.command(root, slot, root/'graph'/(arm+'-graph'), setup)
            opts = vars(native.arguments(cmd))
            require(opts.get('runner_effects') == setup.get('runner_effects'), 'Wrong effect clock')
            return recipe(opts)
        reference = options(CONTROL, ORDINARY)
        for mode in MODES:
            require(options(BASE/mode, config(mode)) == reference, 'Unmatched training command')
    return protocol


def compare_opening(folder):
    baseline = CONTROL/'graph'/folder.name
    training.check_prefix(folder, baseline, 1, identical_updates=False)
    # A metadata difference alone would change the checkpoint digest.
    def head(path):
        weights = torch.load(path/'0000.pt', weights_only=True, map_location='cpu')['model']
        return {k: v for k, v in weights.items() if k.startswith('effects.')}
    new, old = head(folder), head(baseline)
    require(new.keys() == old.keys() and any(not torch.equal(new[k], old[k]) for k in old),
            'No first-update mechanics change')


def result(mode):
    root = BASE/mode
    total, details = training.report(root, config(mode))
    for arm in 'ab':
        original = CONTROL/'graph'/(arm+'-graph')
        opts = json.loads((original/'args.json').read_bytes())
        del opts['shared_encoder']
        require(recipe(opts) == recipe(details[arm][2]), 'Changed settings after launch')
        compare_opening(root/'graph'/(arm+'-graph'))
    return total


def report():
    runs = dict(control=training.report(CONTROL, ORDINARY)[0])
    for mode in MODES:
        runs[mode] = result(mode)
    for arm in 'ab':
        a, b = (runs[k]['learners'][arm]['primary'][0]['effects'] for k in MODES)
        require(a['eligible'] == b['eligible'] and a['sha256'] != b['sha256'],
                'Unexpected opening targets')
    return runs


def main():
    p = argparse.ArgumentParser(description=__doc__)
    task = p.add_mutually_exclusive_group(required=True)
    task.add_argument('--stage', action='store_true')
    task.add_argument('--check', action='store_true')
    task.add_argument('--train', choices=MODES)
    task.add_argument('--verify', choices=MODES)
    task.add_argument('--report', action='store_true')
    args = p.parse_args()
    if args.stage:
        stage()
    protocol = check()
    if args.stage or args.check:
        return protocol
    if args.train:
        root = BASE/args.train
        require(not (root/'graph').exists() and (CONTROL/'trained.json').is_file(),
                'Previous training output or missing baseline')
        training.train(root, config(args.train))
    return result(args.train or args.verify) if args.train or args.verify else report()


if __name__ == '__main__':
    print(json.dumps(main(), allow_nan=False))
