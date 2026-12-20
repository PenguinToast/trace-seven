"""Score E839 mixed starts, E825 uploads or E848 reference KL on E638 development games.

Use --offsets for E825 or --reference-kl for E848. All have the E712 parent pair
and share the archived E769 endpoints. E825 uses different training deals
and draws, so it cannot isolate the effect of the upload implementation.

From game/ with CUDA hidden and the pinned Bun on PATH, use --check to read
only the archived parents, ordinary learners and controls. After training
use --evaluate, or omit flags to verify and compare existing results.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import exclusive
import anchor_panels as archive
from dual_report import require
import exchange_panels as panels
from runner_panels import compare
from scorecard import FINAL, SIDES, TRANSFER, paired


def hard_reference(rows):
    """Replace the learner by Hard in the same seat against each rival."""
    grids = dict(rows, combined=rows['a'] + rows['b'])
    rivals = {**{k: (k,) for k in FINAL}, 'transfer': TRANSFER}
    return {key: {seat: {k: paired(deals, seat, field) for k, field in rivals.items()}
                  for seat in SIDES} for key, deals in grids.items()}


def candidate(fit, learners, previous):
    require(set(learners) == {'a', 'b'}, 'Expected both Scratch learners')
    point = panels.Endpoint(fit, 23, learners)
    seen = {sha for stage in previous.values() for sha in stage.values()} | {panels.PAST_SHA}
    for arm in 'ab':
        sha = point.fingerprint(arm)
        require(sha not in seen and panels.training.digest(point.checkpoint(arm)) == sha,
                'Changed or repeated candidate endpoint')
        seen.add(sha)
    return point


def report(*, check=False, play=False, offsets=False, reference_kl=False):
    require(not (offsets and reference_kl), 'Choose one trial')
    require(not (check and play), 'Choose preflight or evaluation')
    points, rates, fields = archive.setup(anchor=False, launch=check or play)
    rows, times = {}, {}
    for name, point in points.items():
        rows[name], times[name] = archive.read(point, fields)
    result = dict(checkpoints={k: p.hashes for k, p in points.items()}, panel_s=times,
                  games_h=rates, grids={a: f['deals'] for a, f in fields.items()},
                  parent_to_control=compare(rows, 'parent', 'control'),
                  note='E638 development only. Paired intervals cluster rivals by opening and '
                       'condition on these fitted policies. Step caps count as nonwins.')
    if check and not offsets:
        return result

    # Training verifies both complete histories before any new panel can start.
    if reference_kl:
        import reference_trial
        run = reference_trial.report()
        root = reference_trial.RECOVERY if 'resume' in run['learners']['a'] else reference_trial.ROOT
        label, fit = 'reference', root/'graph'
    elif offsets:
        import offset_pair
        label, root, fit = 'offsets', offset_pair.BASE, offset_pair.BASE/'graph'
        run = offset_pair.report()
        plan = offset_pair.plan(offset_pair.CONFIG)
        require(plan.fingerprints == result['checkpoints']['parent'] and plan.rounds == 24,
                'The speed study requires the same two E712 parents')
        result['note'] += ' E825 training deals and draws differ from E769. Compare realized strength only.'
    else:
        import natural_results
        from natural_stream import ROOT
        label, root, fit = 'mixed', ROOT, ROOT/'fit'
        run = natural_results.report()
    endpoint = candidate(fit, run['learners'], result['checkpoints'])
    result['checkpoints'][label] = {arm: endpoint.fingerprint(arm) for arm in 'ab'}
    if check:
        return result
    if play:
        with exclusive(root/'panels.lock'):
            panels.evaluate(endpoint, grid=archive.Grid)
    rows[label], times[label] = archive.read(endpoint, fields)
    if 'games_h' in run:
        rates[label] = run['games_h']
    for baseline in ('control', 'parent'):
        result[baseline+'_to_'+label] = compare(rows, baseline, label)
    result[label+'_vs_hard_control'] = hard_reference(rows[label])
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group()
    action.add_argument('--check', action='store_true')
    action.add_argument('--evaluate', action='store_true')
    trial = parser.add_mutually_exclusive_group()
    trial.add_argument('--offsets', action='store_true', help='Evaluate the existing E825 speed trial')
    trial.add_argument('--reference-kl', action='store_true', help='Evaluate the E848 direct policy penalty')
    args = parser.parse_args()
    print(json.dumps(report(check=args.check, play=args.evaluate, offsets=args.offsets,
                            reference_kl=args.reference_kl), allow_nan=False))
