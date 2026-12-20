"""E772. Mix a 10% outcome residual into voluntary actor credit on both seats.

From game/ use --stage once, --check to revalidate the pair, then --train.
Use --report to read both training histories. With CUDA hidden, --evaluate
plays only missing candidate panels. --panels verifies saved results without play.
Use --hedge on every command for E784, an independent actor gradient trial.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continued_training as training
import native
import runner_trial
from stream_fixture import require


BASE = Path('.neural/terminal-e772')
ROOT = BASE/'mix'
CONTROL = runner_trial.BASE/'control'
ORDINARY = runner_trial.config('control')
CONFIG = dict(ORDINARY, terminal_mix=True)
HEDGE = Path('.neural/hedge-e784/hedge')
TRAINED = 'fe6b9d95d9304d005972275e8dedb5b720110773e3f2265baca266b9ba684b89'
# E726's sampled rollout and exact ordinary PPO input bytes, including returns.
OPENINGS = {
    'a': ('c4035b5e327528f5305e19bed405dbf5b321d1db90352dff298b1283350be804',
          'f0b9c7ab08451a2f487848625233fa17a822a149ead5a72f30d1dc4a79e96f4b'),
    'b': ('230306cbb78803c687cd40bde0089b83d78e9f1158fc02dbd12790622d2cfdd7',
          'bbafb29c5fdc6b044428d27cb756e6bfb121c55d4e6fa9d0c9a8e4958592c076'),
}


def candidate(hedge):
    return (HEDGE, dict(ORDINARY, bounded_hedge=True)) if hedge else (ROOT, CONFIG)


def control():
    raw = (CONTROL/'trained.json').read_bytes()
    require(sha256(raw).hexdigest() == TRAINED, 'Changed E726 training receipt')
    return json.loads(raw)


def stage(*, hedge=False):
    root, _ = candidate(hedge)
    control()
    plan = training.check(CONTROL, ORDINARY)
    require(plan == runner_trial.plan(), 'Unexpected E726 schedule')
    root.parent.mkdir(exist_ok=True)
    root.mkdir()
    for arm in 'ab':
        name = arm+'.json'
        raw = (CONTROL/name).read_bytes()
        require(sha256(raw).hexdigest() == plan.pins[arm], 'Changed E726 schedule')
        with (root/name).open('xb') as out:
            out.write(raw)


def recipe(opts):
    return {k: v for k, v in opts.items() if k not in ('output', 'workload', 'terminal_mix', 'bounded_hedge')}


def opening(folder):
    return next(r for r in training.records(folder) if 'iteration' in r)


def check(*, hedge=False):
    target = candidate(hedge)
    control()
    spec = runner_trial.plan()
    require(training.check(*target) == training.check(CONTROL, ORDINARY) == spec,
            'Changed continuation protocol')
    for slot, arm in enumerate('ab'):
        recipes = []
        for root, config in ((CONTROL, ORDINARY), target):
            dest = root/'graph'/(arm+'-graph')
            opts = vars(native.arguments(training.command(root, slot, dest, config)))
            require(opts.get('bounded_hedge') is config.get('bounded_hedge')
                    and opts.get('terminal_mix') is config.get('terminal_mix') and opts['carry_adam']
                    and opts['shared_encoder'] and opts['epochs'] == 2 and opts['mechanics_weight'] == .2
                    and opts['checkpoint'] == spec.parents[arm] and opts['exe'] == spec.exe
                    and opts['iterations'] == spec.rounds and opts['seed'] == spec.seeds[arm]
                    and opts['workload'] == root/(arm+'.json') and opts['output'] == dest
                    and training.matches_credit(opts, config), 'Changed E726 fork assignment')
            recipes.append(recipe(opts))
        require(recipes[0] == recipes[1], 'Unmatched learner settings')
        original = opening(CONTROL/'graph'/(arm+'-graph'))
        require((original['rollout_sha256'], original['behavior_sha256']) == OPENINGS[arm]
                and original['teacher_free'] is True and original['iteration'] == 0
                and original['games'] == 432, 'Changed E726 opening')
    return dict(rounds=spec.rounds, parents=spec.fingerprints, ages=spec.ages,
                simulator=spec.exe_sha256, deals=spec.pins, seeds=spec.seeds,
                **(dict(bounded_hedge=True) if hedge else dict(terminal_mix=.1)))


def compare_opening(folder, *, hedge=False):
    """Check the accepted first round before collecting from the updated policy."""
    arm = folder.name[0]
    root, _ = candidate(hedge)
    require(arm in OPENINGS and folder.resolve() == (root/'graph'/(arm+'-graph')).resolve(),
            'Unexpected E726 fork learner')
    if hedge:
        training.check_prefix(folder, CONTROL/'graph'/folder.name, 1, identical_updates=False)
        row = opening(folder)
        require((row['rollout_sha256'], row['behavior_sha256']) == OPENINGS[arm]
                and row['teacher_free'] is True and row['iteration'] == 0 and row['games'] == 432
                and not row.get('terminal_mix'), 'Changed E784 opening')
        return
    # Only the actor advantages are restored in this counterfactual hash.
    # A change to any return, log probability, value or recurrent input fails.
    training.check_prefix(folder, CONTROL/'graph'/folder.name, 1, identical_updates=False,
                          standard_credit=True)
    row = opening(folder)
    require((row['rollout_sha256'], row['baseline_behavior_sha256']) == OPENINGS[arm]
            and row['iteration'] == 0 and row['teacher_free'] is True and row['games'] == 432
            and row['behavior_sha256'] != row['baseline_behavior_sha256'],
            'Changed E726 opening or missing actor credit intervention')
    from terminal_mix import verify
    verify(row['terminal_mix'], row['games'], row['decisions'])
    require(all(row['terminal_mix'][seat]['changed'] > 0 for seat in ('corp', 'runner')),
            'Missing opening actor credit change on one seat')


def report(*, hedge=False):
    root, config = candidate(hedge)
    previous = control()
    ordinary, before = training.report(CONTROL, ORDINARY)
    run, after = training.report(root, config)
    for arm in 'ab':
        old = ordinary['learners'][arm]['checkpoints']
        new = run['learners'][arm]['checkpoints']
        require(old == previous['learners'][arm]['checkpoints'] and old[0] != new[0] and old[-1] != new[-1],
                'Changed control or repeated treatment checkpoint')
        require(before[arm][1] == after[arm][1] and recipe(before[arm][2]) == recipe(after[arm][2]),
                'Changed opening shuffle or training settings')
        compare_opening(root/'graph'/(arm+'-graph'), hedge=hedge)
    return {'control': ordinary, root.name: run}


def panels(*, play, hedge=False):
    import exchange_panels as evaluation
    from runner_panels import Parents, compare, parent_field, preflight, seconds

    grid = Parents(runner_trial.plan())
    target, _ = candidate(hedge)
    treatment = target.name
    runs = report(hedge=hedge)
    points = {name: evaluation.Endpoint(root/'graph', grid.schedule.rounds-1, runs[name]['learners'])
              for name, root in (('control', CONTROL), (treatment, target))}
    checks = {name: {a: point.fingerprint(a) for a in 'ab'} for name, point in points.items()}
    require(len({v for pair in checks.values() for v in pair.values()}) == 4, 'Repeated endpoint')
    if play:
        preflight(grid)
    # Never regenerate the historical parent, controls or ordinary candidate.
    reference = parent_field(grid, play=False)
    fields = reference['fields']
    for arm in 'ab':
        if play:
            require(evaluation.settings(arm, grid=grid, check_cache=True) == fields[arm],
                    'Changed E726 control cache')
        for name, point in points.items():
            require(evaluation.training.digest(point.checkpoint(arm)) == checks[name][arm],
                    'Wrong endpoint weights')
    times = dict(parent=reference['panel_s'])
    rows = dict(parent={})
    for name, point in points.items():
        if play and name == treatment:
            evaluation.evaluate(point, grid=grid)
        rows[name], times[name] = {}, {}
        for arm in 'ab':
            folder = point.panel(arm)
            change, current, parent, new, old = evaluation.training.matched_panels(folder, grid.panel(arm))
            require(change == 'checkpoint' and parent == fields[arm]
                    and current == dict(parent, checkpoint=checks[name][arm]), 'Unmatched E726 panel')
            require(rows['parent'].setdefault(arm, old) == old, 'Changed parent outcomes')
            rows[name][arm] = new
            times[name][arm] = seconds(folder, current, True)
    return dict(fields=fields, panel_s=times, games_h={k: r['games_h'] for k, r in runs.items()},
                checkpoints=checks, **{old+'_to_'+treatment: compare(rows, old, treatment)
                                     for old in ('control', 'parent')})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--hedge', action='store_true', help='E784 bounded logit update on the same deals')
    task = parser.add_mutually_exclusive_group(required=True)
    for name in ('stage', 'check', 'train', 'report', 'evaluate', 'panels'):
        task.add_argument('--'+name, action='store_true')
    args = parser.parse_args()
    if args.stage:
        stage(hedge=args.hedge)
    protocol = check(hedge=args.hedge)
    if args.stage or args.check:
        return protocol
    if args.train:
        root, config = candidate(args.hedge)
        require(not (root/'graph').exists(), 'Existing E726 fork output')
        training.train(root, config)
    if args.evaluate or args.panels:
        return panels(play=args.evaluate, hedge=args.hedge)
    return report(hedge=args.hedge)


if __name__ == '__main__':
    print(json.dumps(main(), allow_nan=False))
