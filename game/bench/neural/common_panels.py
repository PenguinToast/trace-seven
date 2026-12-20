"""E766. Replicate uniform Runner play exploration on the E686 development grids.

From game/ with CUDA hidden, use --check even before staging. After trained.json
arrives, --evaluate plays only the two new endpoints. Omit flags for readback.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continued_growth as growth
from continued_panels import CONTROL, Start
import continued_training as training
from dual_report import digest, require
import exchange_panels as panels
from offer_trial import recipe


BASE = Path('.neural/common-e766')
CONFIG = dict(dispatch=True, two_step=False, play_prior='common')
# The E673 reference covers the evaluator, model and game rules. Also bind
# the panel launcher, which predates play offsets and uses ordinary logits.
LAUNCHER = 'ed9ed910de64bfc02fee0e95fed71b1086004e4b1b5e4ee2894d3c864a048124'


def archived(*, preflight):
    stage = growth.STAGES[0]
    schedule = training.schedule(CONFIG)
    require(stage.number == 686 and stage.root == CONTROL and schedule == training.schedule(stage.config),
            'Expected the ordinary E686 training schedule')
    parent = Start()
    run, control = growth.check_run(stage, parent, schedule.ages)
    if preflight:
        if any((BASE/(a+'.json')).exists() for a in 'ab'):
            training.check(BASE, CONFIG)
        launcher = panels.FROZEN/'bench/neural/panel.py'
        require(digest(launcher.read_bytes().replace(b'\r\n', b'\n')) == LAUNCHER,
                'Changed frozen CPU panel launcher')
        # This checks both executable and checkpoint identities, the full
        # reference hash and every cached control before allowing any play.
        panels.suite('ordinary', dict(control=parent, ordinary=control), check=True)
    fields = {a: panels.settings(a) for a in 'ab'}
    require(len({key for s in fields.values() for key in s['controls'].values()}) == 8,
            'Shared controls between grids')
    start = panels.report('start', dict(start=parent), fields)
    prior = panels.report('ordinary', dict(control=parent, ordinary=control), fields)
    growth.check_scores(CONTROL, 'start', start, 'E475', {})
    growth.check_scores(CONTROL, 'ordinary', prior, 'E542', dict(ordinary=run['games_h']))
    fields = {a: dict(fields[a], checkpoint=parent.fingerprint(a)) for a in 'ab'}
    return fields, run, parent, control, start, prior


def candidate(control):
    saved = growth.read(BASE/'trained.json')
    run, _ = training.report(BASE, CONFIG)
    require(saved == json.loads(json.dumps(run, allow_nan=False)), 'Changed E766 training receipt')
    point = panels.Endpoint(BASE/'graph', training.ROUNDS-1, run['learners'])
    for arm in 'ab':
        prior = growth.read(control.directory/(arm+'-graph')/'args.json')
        current = growth.read(point.directory/(arm+'-graph')/'args.json')
        # The offset changes behavior from game one. Match initial weights,
        # seeds, workloads and learner settings, never sampled trajectories.
        require('play_prior' not in prior and current.get('play_prior') == 'common'
                and recipe(prior) == recipe(current)
                and panels.training.digest(point.checkpoint(arm)) == point.fingerprint(arm),
                'Different training recipe or endpoint')
    return run, point


def contrast(report, before, after):
    return dict(baseline=before, candidate=after, combined=report['combined'],
                **{a: report[a]['performance'] for a in 'ab'})


def main(*, check=False, play=False):
    require(not (check and play), 'Choose preflight or evaluation')
    fields, ordinary, parent, control, start, prior = archived(preflight=check or play)
    if check:
        preview = panels.Endpoint(BASE/'graph', training.ROUNDS-1, {})
        return dict(fields=fields, reference=panels.REFERENCE, past=panels.PAST_SHA,
                    parents={a: parent.fingerprint(a) for a in 'ab'},
                    ordinary={a: control.fingerprint(a) for a in 'ab'},
                    commands=[panels.command(preview, a) for a in 'ab'])
    run, point = candidate(control)
    return compare('common', fields, ordinary, parent, control, start, prior, run, point, play=play)


def compare(name, fields, ordinary, parent, control, start, prior, run, point, *, play):
    require(name in ('common', 'hedge'), 'Unexpected E686 comparison')
    points = dict(parent=parent, control=control)
    points[name] = point
    checks = {k: {a: p.fingerprint(a) for a in 'ab'} for k, p in points.items()}
    require(len({sha for pair in checks.values() for sha in pair.values()} | {panels.PAST_SHA}) == 7,
            'Repeated endpoint or reserved opponent')
    if play:
        panels.evaluate(point)
    # Pair raw outcomes with each baseline separately. The comparisons share
    # all candidate games, so their confidence intervals are correlated.
    change = panels.report(name, {'control': control, name: point}, fields)
    direct = panels.report(name, {'control': parent, name: point}, fields)
    times = {k: {a: report[a]['panel_s'] for a in 'ab'}
             for k, report in [('parent', start), ('control', prior), (name, change)]}
    return dict(fields=fields, checkpoints=checks, panel_s=times,
                games_h={'control': ordinary['games_h'], name: run['games_h']},
                parent_to_control=contrast(prior, 'parent', 'control'),
                **{'control_to_'+name: contrast(change, 'control', name),
                   'parent_to_'+name: contrast(direct, 'parent', name)})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--evaluate', action='store_true')
    args = parser.parse_args()
    print(json.dumps(main(check=args.check, play=args.evaluate), allow_nan=False))
