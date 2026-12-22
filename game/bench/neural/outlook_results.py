"""E1351. Compare opening credit against ordinary training on two paired grids.

Run outlook_results.py ATTEMPT [--controller LOG] in operator game/.
Use --families on CPU after publication to test family sensitivity.
No model weights are loaded. Only the endpoint Runner transfer contrast
screens for replication. Other outcomes and costs remain diagnostics.
"""
from argparse import ArgumentParser
import json
from math import isfinite
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from circuit_gate import _adapt
from dual_report import require
from forecast_results import Study
import outlook_gate
import outlook_plan as plan
import queue_outlook as worker
from scorecard import SIDES, TRANSFER
from span_window import _bind
import tempo_results as paired


RATE = 3e-6
ARMS = ('base', 'outlook')


def protocol():
    plan.check_pairing()
    require(plan.TARGET == Path('.neural/cloud-outlook-e1351')
            and tuple(plan.SEEDS) == worker.CROSSOVER.jobs == ('outlook-a', 'outlook-b')
            and tuple(plan.LANES) == paired.base.LANES
            and set(plan.WORKLOADS) == {f'{job}-{slot}' for job in plan.SEEDS for slot in (0, 1)}
            and all(plan.WORKLOADS[job+'-0'] == plan.WORKLOADS[job+'-1'] for job in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2
            and all(worker.rate(job, slot) == RATE for job in plan.SEEDS for slot in (0, 1))
            and all(re.fullmatch('[0-9a-f]{64}', pin or '')
                    for pin in (plan.PLAN, plan.LAUNCH, *plan.WORKLOADS.values())), 'Changed Outlook schedule')
    return Study(root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS, seeds=plan.SEEDS,
                 arms={k: {} for k in plan.LANES}, manifest=plan.PLAN, launch=plan.LAUNCH,
                 reference=plan.REFERENCE)


def _coverage(files, runs):
    check = _adapt(paired.coverage, 'from stream_epoch import verify', 'from queue_outlook import verify')
    return check(files, runs, streamed=True)


_training = _bind(paired.training, plan=plan)


def training(files, course, name, lane, rate):
    """Check all 40 assignments including restored markers. Count labels only once."""
    require(rate == RATE, 'Wrong Outlook rate')
    device, slot = tuple(plan.SEEDS).index(name), plan.LANES.index(lane)
    result = _training(files, course, name, lane, rate)
    totals = dict(games=0, roots=0, terminals=0, changed=0)
    enabled = plan.TREATMENT[name] == slot
    for i in range(plan.ROUNDS):
        row = json.loads(files[f'{lane}/{i:04d}.ready.json'])
        require('outlook' in row and not ({'age', 'placement', 'stitch', 'unroll'} & row.keys()),
                'Missing or mixed Outlook assignment')
        proof = row['outlook']
        outlook_gate.verify(proof, device, i, False, slot=slot, log=row['log'])
        require(proof['enabled'] is enabled, 'Wrong Outlook lane')
        for k in totals:
            totals[k] += proof[k]
    phases = result['epoch2'].values()
    choices = sum(p['choices'] for p in phases)
    require(totals['games'] == 432*plan.ROUNDS and 0 < totals['roots'] <= choices
            and (totals['changed'] > 0) is enabled, 'Incomplete Outlook exposure')
    result.update(credit=dict(enabled=enabled, **totals),
                  epoch2_behavior_kl=sum(p['choices']*p['behavior_kl'] for p in phases)/choices)
    return result


# The paired reader names the second lane assignment "fast". Keep its
# same-opening checks, but compare equal rates and publish the actual arm.
_detail = _bind(paired.detail, worker=worker, plan=plan, training=training, RATES=dict(base=RATE, fast=RATE))


def detail(files, panels, *, slot, course):
    require(type(slot) is int and slot in (0, 1) and plan.TREATMENT[tuple(plan.SEEDS)[slot]] == 1-slot,
            'Changed Outlook assignment')
    opening = [json.loads(files[f'{lane}/0000.ready.json']) for lane in plan.LANES]
    a, b = (r['log'][-4] for r in opening)
    require(files['lane0/0000.choices.json'] == files['lane1/0000.choices.json']
            and all(a[k] == b[k] and re.fullmatch('[0-9a-f]{64}', a[k])
                    for k in ('rollout_sha256', 'behavior_sha256'))
            and a['decisions'] == b['decisions'] > 0, 'Changed opening inputs or behavior')
    result = _detail(files, panels, slot=slot, course=course)
    worker.match_opening(*(r['outlook'] for r in opening))
    arms = result['training']
    arms['outlook'] = arms.pop('fast')
    for row in result['rows']:
        row['outlook'] = row.pop('fast')
        row['outlook_caps'] = row.pop('fast_caps')
        row['_scores']['outlook'] = row['_scores'].pop('fast')
    return result


_combine = _bind(_adapt(paired.combine, "gap = effect('fast', 'base')", "gap = effect('outlook', 'base')"),
                 RATES=ARMS)


def combine(summary, rows, *, hours=None):
    require(paired.plan.ROUNDS == plan.ROUNDS == 40, 'Different paired endpoint')
    _combine(summary, rows, hours=hours)
    summary['outlook_minus_base'] = summary.pop('fast_minus_base')


def replication(rows):
    """Use the E1259 screen with the complete two-seat, two-age grid."""
    from stitch_results import replication as screen
    require(len(rows) == 2*len(SIDES)*len(paired.GROUPS)
            and {(r['update'], r['seat'], r['opponent']) for r in rows}
            == {(t, s, k) for t in (16, 40) for s in SIDES for k in paired.GROUPS}
            and paired.GROUPS['transfer'] == TRANSFER == ('medium', 'guarded', 'past'),
            'Missing or repeated Outlook comparison')
    return screen([dict(r, stitch_minus_base=r['outlook_minus_base']) for r in rows])


def device_cost(device):
    """The arms share a GPU clock. Never add overlapping child runtimes."""
    runs = device['training']
    for arm, row in device['detail']['training'].items():
        lane = row['lane']
        require(row['credit']['enabled'] is (arm == 'outlook')
                and runs[lane]['games'] == row['credit']['games']
                and runs[lane]['decisions'] == sum(p['choices'] for p in row['epoch2'].values()),
                'Accepted work does not match PPO exposure')
    if device['resumed']:
        return None
    totals = device['totals']
    games = sum(row['games'] for row in runs.values())
    decisions = sum(row['decisions'] for row in runs.values())
    train, elapsed = totals['seconds'], totals['through_panels_s']
    require(games == totals['games'] and 0 < train < elapsed and isfinite(elapsed),
            'Changed device timing or accepted counts')
    return dict(games=games, decisions=decisions, gpu_hours=train/3600,
                games_h=games*3600/train, voluntary_s=decisions/train,
                through_panels_games_h=games*3600/elapsed, through_panels_voluntary_s=decisions/elapsed)


_summarize = _bind(paired.summarize, plan=plan, combine=combine)


def summarize(devices, parents):
    result = _summarize(devices, parents)
    result['replication'] = replication(result['summary'])
    for device in devices:
        device['pace'] = device_cost(device)
    result['note'] = (
        'Outlook minus ordinary at fixed 3e-6. Two-round credit has weight .25 at each Runner opening. '
        'Each 95% interval pairs the same opening across arms and opponents within two fixed grids, '
        'conditional on these learners. Count each control once. Only Runner transfer at 40 screens '
        'for a fresh replication. Review Corp losses and reversals separately. Per-GPU rates count '
        'both overlapping learners once. Strength per mean GPU-hour uses total training time divided '
        'by four learners. Omit interrupted clocks. KL weights the second pass by voluntary choices.')
    return result


report = _bind(paired.report, protocol=protocol, plan=plan, detail=detail, summarize=summarize,
               _coverage=_coverage)


def crossed(rows, grids):
    """Secondary check with both grids resampled on the same family pairs.

    NumPy is needed only for this post-publication CPU analysis. Check
    score totals and directions again after joining by physical families.
    """
    import order_replication as compare
    names = ('parent', 'hard_control', *ARMS)
    align = _bind(compare.crossover, NAMES=names)
    require(len(grids) == 2 and [g['key'] for g in grids] == [job+'-dev' for job in plan.SEEDS],
            'Changed development streams')
    corp, runner = (sorted({f[i] for f in grids[0]['families']}) for i in (0, 1))
    require(len(corp) == len(runner) == 12, 'Incomplete development families')
    order = [(c, r) for c in corp for r in runner]
    sample = compare.weights()
    results = []
    for row in rows:
        key = (row['update'], row['seat'], row['opponent'])
        scores = align(grids, key, order)
        rivals = len(paired.GROUPS[key[2]])
        require(dict(zip(names, scores.sum((0, 2)), strict=True)) == row['wins']
                and row['games'] == 288*rivals, 'Changed development wins')
        parent, control, base, outlook = scores.transpose(1, 0, 2)
        effects = dict(outlook_minus_base=outlook-base, outlook_minus_parent=outlook-parent,
                       base_minus_parent=base-parent, outlook_minus_control=outlook-control)
        estimates = {k: compare.effect(x, rivals, sample) for k, x in effects.items()}
        gap = estimates['outlook_minus_base']
        actual = row['outlook_minus_base']
        require(abs(gap['pp'] - actual['pp']) < 1e-8 and gap['net'] == actual['net_by_grid'],
                'Changed paired direction or scale')
        results.append(dict(key=key, estimates=estimates))
    return results


def families(attempt):
    import order_replication as compare
    result, grids, pin = compare.read(sys.modules[__name__], attempt, 'outlook')
    return dict(publication=pin, replication=result['replication'], comparisons=crossed(result['summary'], grids))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument('--controller', type=Path)
    mode.add_argument('--families', action='store_true')
    args = cli.parse_args()
    value = families(args.attempt) if args.families else report(args.attempt, args.controller)
    print(json.dumps(value, allow_nan=False))
