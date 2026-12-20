"""Read the ordinary E542 → E686 → E689 → E699 learning curve from disk.

From game/ with the training Python, run continued_growth.py [--through 689].
No trainer, simulator or evaluation is launched. The A and B learners run
concurrently on one GPU and play different, fixed development grids.
"""
import argparse
from dataclasses import dataclass
from hashlib import sha256
import json
from math import fsum, isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_training
import continued_panels as panels
import continued_training as training
import exchange_panels as scoring
from scorecard import FINAL, SIDES
from stream_fixture import require


@dataclass(frozen=True)
class Stage:
    number: int
    name: str
    root: Path
    config: dict
    pin: str


# Bind the operator reports emitted by continued_training.report. This avoids
# reopening hundreds of intermediate model and optimizer files on each read.
STAGES = (
    Stage(686, 'ordinary', panels.CONTROL, dict(dispatch=True, two_step=False),
          '0453a4d5c6047c13e6eae43396870f43c5a50dfc1e43e8dd169fac1a8a658bf2'),
    Stage(689, 'extended', panels.EXTENDED, after_training.ORDINARY,
          '5200c27218f42a4bafbda180e6df1ef9af6cc48c4da5ed1bbc317f55ac875fc4'),
    Stage(699, 'after', panels.AFTER, after_training.CONFIG,
          '0fb031e3902071631320b7ea018f75ef70209271f69faf9710b8ae183bdd6e6b'),
)


def read(path):
    return json.loads(path.read_bytes())


def check_run(stage, previous, ages):
    root = stage.root
    path = root/('control.log' if stage.number == 686 else 'ordinary.log')
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == stage.pin, 'Changed training report')
    total = json.loads(raw)
    plan = training.check(root, stage.config)
    graph = root/'graph'
    clock, finish = read(graph/'clock.json'), read(graph/'finish.json')
    learners = total['learners']
    endpoint = scoring.Endpoint(graph, plan.rounds-1, learners)
    require(clock['continuation'] == stage.config and clock['serial'] is False
            and clock['starts'] == [0, 0] and clock['rounds'] == plan.rounds
            and total['timeline']['overlap_s'] > 0 and set(learners) == set('ab')
            and total['seconds'] == total['timeline']['seconds'] == finish['end']-clock['start']
            and total['games_h'] == total['games']*3600/total['seconds'], 'Wrong continuation clock')
    for arm, lane in learners.items():
        args = read(graph/(arm+'-graph')/'args.json')
        require(args['initial_sha256'] == args['checkpoint_sha256'] == previous.fingerprint(arm)
                == plan.fingerprints[arm] and args['seed'] == plan.seeds[arm]
                and ages[arm] == plan.ages[arm] < lane['final_step']
                and args['carry_adam'] is args['shared_encoder'] is True
                and args['workload_sha256'] == plan.pins[arm] and args['iterations'] == plan.rounds
                and lane['games'] == plan.rounds*432
                and endpoint.fingerprint(arm) == scoring.training.digest(endpoint.checkpoint(arm)),
                'Changed parent, training stream, optimizer age or endpoint')
    return total, endpoint


def budget(runs):
    """Count each segment once, including startup, verification, recovery and drain."""
    seconds = fsum(r['seconds'] for r in runs)
    games = sum(r['games'] for r in runs)
    require(runs and all(isfinite(r['seconds']) and r['seconds'] > 0
                         and r['games'] == 2*r['learners']['a']['games'] == 2*r['learners']['b']['games'] > 0
                         and r['decisions'] == sum(r['learners'][arm]['decisions'] for arm in 'ab')
                         for r in runs), 'Unbalanced exposure or invalid duration')
    return dict(games_per_learner=games//2, total_games=games,
                voluntary_by_arm={a: sum(r['learners'][a]['decisions'] for r in runs) for a in 'ab'},
                gpu_seconds=seconds, games_h=games*3600/seconds)


def rates(row, cost):
    n = row['games']
    delta = 100*row['delta']
    return dict(games=n, before=row['before'], after=row['after'], hard_control=row['hard_control'],
                gained=row['gained'], lost=row['lost'], caps=row['caps'], win_pct=100*row['after']/n,
                delta_pp=delta, paired95_pp=[100*x for x in row['paired95']] if row['paired95'] else None,
                pp_per_10k_each=delta*10000/cost['games_per_learner'],
                pp_per_10k_total=delta*10000/cost['total_games'],
                pp_per_gpu_hour=delta*3600/cost['gpu_seconds'])


def comparison(before, scores, runs):
    """Use the original deal-paired interval for each contrast, even across many stages."""
    cost = budget(runs)
    result = dict(before=before, cost=cost)
    for group in ('a', 'b', 'combined'):
        panel = scores[group] if group == 'combined' else scores[group]['performance']
        result[group] = {side: {k: rates(panel['rows'][side][k], cost)
                                for k in (*FINAL, 'transfer', 'medium_guarded')} for side in SIDES}
        for side, fields in panel['families'].items():
            for k, axes in fields.items():
                result[group][side][k]['families'] = {
                    axis: dict(improved=data['improved'], tied=data['tied'], declined=data['declined'],
                               leave_one_out_pp=[100*x for x in data['leave_one_out']])
                    for axis, data in axes.items()}
    return result


def check_scores(root, name, data, baseline, speeds):
    saved = read(root/(name+'.json'))
    expected = dict(data, baseline=baseline, games_h=speeds)
    require(saved == json.loads(json.dumps(expected, allow_nan=False)), 'Changed saved panel report')


def outcomes(name, start, previous, endpoint, field):
    # Pair the raw outcomes again for each reference. Adjacent deltas share
    # the intervening policy and their confidence intervals cannot be added.
    def paired(control):
        return scoring.report(name, {'control': control, name: endpoint}, field)

    recent = paired(previous)
    return recent, recent if previous is start else paired(start)


def report(through=699):
    require(through in {s.number for s in STAGES}, 'Unknown final stage')
    for stage in STAGES:
        if stage.number <= through:
            require((stage.root/(stage.name+'.json')).is_file(), f'Waiting for verified E{stage.number} panels')
    field = {arm: scoring.settings(arm) for arm in 'ab'}
    start = previous = panels.Start()
    check_scores(panels.CONTROL, 'start', scoring.report('start', dict(start=start), field), 'E475', {})
    ages = {arm: training.ADAM_STEPS[training.SOURCES[arm]] for arm in 'ab'}
    runs, curve = [], {}
    baseline, prior, earlier = 'E542', 'E542', {}
    for stage in STAGES:
        total, endpoint = check_run(stage, previous, ages)
        runs.append(total)
        name = stage.name
        speeds = {name: total['games_h']}
        recent, direct = outcomes(name, start, previous, endpoint, field)
        check_scores(stage.root, name, recent, baseline, earlier | speeds)
        label = f'E{stage.number}'
        curve[label] = dict(training_sha256=stage.pin, checkpoints={a: endpoint.fingerprint(a) for a in 'ab'},
                            cpu_panel_s={a: recent[a]['panel_s'] for a in 'ab'},
                            stage=comparison(prior, recent, [total]),
                            cumulative=comparison('E542', direct, runs))
        if stage.number == through:
            break
        previous, prior, earlier, baseline = endpoint, label, speeds, name
        ages = {a: total['learners'][a]['final_step'] for a in 'ab'}
    return dict(curve=curve, note=(
        'Both learners share one GPU. Rates use elapsed training time only, including both arms. '
        'Per 10k each uses games per learner. Per 10k total uses all training games. '
        'Paired 95% intervals cluster opponents by opening on the fixed development grids. '
        'They are conditional on these policies. Stages reuse evaluation deals and are correlated.'))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--through', choices=[s.number for s in STAGES], type=int, default=699)
    print(json.dumps(report(parser.parse_args().through), allow_nan=False))
