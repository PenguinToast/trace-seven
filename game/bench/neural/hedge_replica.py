"""E792. Independent bounded-logit replication on both E686 Scratch parents.

From game/ run --stage, --train, then --evaluate with CUDA hidden.
Use --check, --report or --panels for read-only verification.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common_panels as evaluation
import continued_training as training
from dual_report import require
import native
from terminal_trial import opening, recipe


ROOT = Path('.neural/hedge-e792')
CONTROL = evaluation.CONTROL
ORDINARY = dict(dispatch=True, two_step=False)
CONFIG = dict(ORDINARY, bounded_hedge=True)
OPENINGS = {
    'a': ('0514cb2564d5dc1104d4f630225b934c3ee09f6518e1523754bdecd4b51e11fb',
          'b50c4398b4eef5f9f6e5602e9cbc6b09b1e2656c24357c25c40c9be5f070d657'),
    'b': ('9053dec05e3af06a83400d7f083f4d002dbe6a9ec4296948f97774698f678707',
          '71ccf1428098d9b2b112159030382951a1595f47db647942143444611a99bc00'),
}


def verify(row, arm):
    require((row['rollout_sha256'], row['behavior_sha256']) == OPENINGS[arm]
            and row['teacher_free'] is True and row['iteration'] == 0 and row['games'] == 432,
            'Different E686 opening')


def compare_opening(folder):
    arm = folder.name[0]
    require(arm in OPENINGS and folder.resolve() == (ROOT/'graph'/(arm+'-graph')).resolve(),
            'Unexpected bounded-logit replica')
    training.check_prefix(folder, CONTROL/'graph'/folder.name, 1, identical_updates=False)
    verify(opening(folder), arm)


def check(*, stage=False):
    plan = training.check(CONTROL, ORDINARY)
    if stage:
        ROOT.mkdir()
        for arm in 'ab':
            (ROOT/(arm+'.json')).write_bytes((CONTROL/(arm+'.json')).read_bytes())
    require(training.check(ROOT, CONFIG) == plan and plan.seeds == {'a': 1013, 'b': 1019}
            and plan.rounds == 24, 'Wrong replica schedule')
    for slot, arm in enumerate('ab'):
        settings = []
        for root, config in ((CONTROL, ORDINARY), (ROOT, CONFIG)):
            path = root/'graph'/(arm+'-graph')
            opts = vars(native.arguments(training.command(root, slot, path, config)))
            require(opts.get('bounded_hedge') is config.get('bounded_hedge') and opts['carry_adam']
                    and opts['epochs'] == 2 and opts['shared_encoder'] and opts['mechanics_weight'] == .2
                    and opts['checkpoint'] == plan.parents[arm] and opts['seed'] == plan.seeds[arm]
                    and opts['exe'] == plan.exe and opts['iterations'] == plan.rounds
                    and opts['workload'] == root/(arm+'.json') and opts['output'] == path
                    and training.matches_credit(opts, config), 'Wrong replica settings')
            settings.append(recipe(opts))
        require(settings[0] == settings[1], 'Unmatched settings')
        verify(opening(CONTROL/'graph'/(arm+'-graph')), arm)
    return dict(parents=plan.fingerprints, seeds=plan.seeds, deals=plan.pins, rounds=plan.rounds)


def report():
    run, _ = training.report(ROOT, CONFIG)
    for arm in 'ab':
        compare_opening(ROOT/'graph'/(arm+'-graph'))
        prior = evaluation.growth.read(CONTROL/'graph'/(arm+'-graph')/'args.json')
        # Compare raw manifests on both sides. The session report removes shared_encoder.
        current = evaluation.growth.read(ROOT/'graph'/(arm+'-graph')/'args.json')
        require(current['shared_encoder'] is True and recipe(prior) == recipe(current)
                and 'bounded_hedge' not in prior
                and current.get('bounded_hedge') is True and 'terminal_mix' not in current,
                'Changed settings in actual comparison')
    return run


def panels(*, play):
    archive = evaluation.archived(preflight=play)
    run = report()
    require(json.loads(json.dumps(run, allow_nan=False)) == evaluation.growth.read(ROOT/'trained.json'),
            'Changed replica training report')
    point = evaluation.panels.Endpoint(ROOT/'graph', training.ROUNDS-1, run['learners'])
    require(all(evaluation.panels.training.digest(point.checkpoint(a)) == point.fingerprint(a)
                for a in 'ab'), 'Changed replica endpoint')
    return evaluation.compare('hedge', *archive, run, point, play=play)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    for name in ('stage', 'check', 'train', 'report', 'evaluate', 'panels'):
        mode.add_argument('--'+name, action='store_true')
    args = parser.parse_args()
    spec = check(stage=args.stage)
    if args.stage or args.check:
        evaluation.archived(preflight=True)
        return spec
    if args.train:
        require(not (ROOT/'graph').exists(), 'Already launched')
        training.train(ROOT, CONFIG)
    if args.evaluate or args.panels:
        return panels(play=args.evaluate)
    return report()


if __name__ == '__main__':
    print(json.dumps(main(), allow_nan=False))
