"""E815. Check paired action interaction results and the 32/96 collector crossover.

From game/ run python -IB bench/neural/interaction_results.py ATTEMPT after
both terminal uploads. Read the signed archives and receipts without loading
models. Keep restored outcomes, but exclude interrupted timing comparisons.
"""
import argparse
import json
from math import fsum, isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import family_effects
import curve_results as base
from dual_report import digest, require
import group_clock
import group_results
from handoff_crossover import Crossover, schedule
import interaction_plan as plan
import interaction_rule
from mechanics_results import costs
import phase_weight_results as paired
from queue_interaction import verify_log
from scorecard import SIDES
import shared_epoch
import shared_results
import span_parents
from span_results import GROUPS
from tail_results import contrasts


def protocol():
    require(plan.adapter is interaction_rule and plan.FIELD == plan.LABEL == 'interaction'
            and plan.ENABLED == 'diagonal'
            and list(plan.SEEDS.items()) == [('interaction-a', (1283, 1283)), ('interaction-b', (1289, 1289))]
            and interaction_rule.PARENTS == {'interaction-'+k: span_parents.PARENTS['span-'+k] for k in 'ab'}
            and plan.CROSSOVER == Crossover(group_clock.INTERACTION_JOBS)
            and set(plan.WORKLOADS.values()).isdisjoint(plan.original.WORKLOADS.values())
            and digest(Path(shared_epoch.__file__).read_bytes().replace(b'\r\n', b'\n'))
            == plan.SCRIPTS['shared_epoch.py'], 'Unexpected interaction assignment or verifier')
    return paired.protocol(study=plan, root=group_clock.INTERACTION, prefix='interaction')


def training(files, name, lane, enabled):
    def check(log, expected):
        require(expected['diagonal'] is enabled and expected['shared'] is True and len(log) >= 4
                and not any('interaction' in r for r in (*log[:-4], *log[-3:])),
                'Misplaced interaction evidence')
        verify_log(log, enabled)

    result = group_results.training(files, plan.SEEDS[name][0], lane, .003, adapter=plan.adapter, check=check)
    return dict(result, diagonal=enabled, gain=float(enabled))


def rates(blocks):
    """Pool completed games over GPU seconds, with and without the first pair of each block."""
    require(len(blocks) in (8, 16), 'Incomplete handoff crossover')
    orders = []
    for offset in range(0, len(blocks), 8):
        rows = blocks[offset:offset+8]
        require([r['start'] for r in rows] == list(range(8, 40, 4)), 'Missing or repeated handoff block')
        orders.append(tuple(r['threshold'] for r in rows))
    expected = {schedule(i)[8::4] for i in (0, 1)}
    require(len(set(orders)) == len(orders) and set(orders) <= expected, 'Wrong handoff order')
    require(all(r['games'] == 8*432 and r['interior_games'] == 6*432
                and all(type(r[k]) in (float, int) and isfinite(r[k]) for k in ('seconds', 'interior_s'))
                and 0 < r['interior_s'] < r['seconds'] for r in blocks), 'Invalid handoff timing')
    result = {}
    for threshold in (32, 96):
        rows = [r for r in blocks if r['threshold'] == threshold]
        games, elapsed = sum(r['games'] for r in rows), fsum(r['seconds'] for r in rows)
        inside, duration = sum(r['interior_games'] for r in rows), fsum(r['interior_s'] for r in rows)
        result[f'at{threshold}'] = dict(games=games, seconds=elapsed, games_h=3600*games/elapsed,
                                       interior_games=inside, interior_s=duration,
                                       interior_games_h=3600*inside/duration)
    return dict(result, rate_ratio=result['at96']['games_h']/result['at32']['games_h'],
                interior_rate_ratio=result['at96']['interior_games_h']/result['at32']['interior_games_h'])


def detail(files, panels, *, slot):
    require(slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Unmatched interaction schedules')
    name = tuple(plan.SEEDS)[slot]
    control, diagonal = base.LANES[slot], base.LANES[plan.TREATMENT[name]]
    arms = dict(control=training(files, name, control, False), diagonal=training(files, name, diagonal, True))
    rows = list(contrasts(panels, control, diagonal))
    for row in rows:
        row['diagonal'] = row.pop('tail')
        row['diagonal_caps'] = row.pop('tail_caps')
    new, old = (panels[lane+'-40'][1] for lane in (diagonal, control))
    families = {s: {k: family_effects(new, old, s, rivals) for k, rivals in GROUPS.items()} for s in SIDES}
    study = json.loads(files['study.json'])
    handoff = None
    if study['resumed']:
        plan.CROSSOVER.verify_archive(name, files)
    else:
        blocks = plan.CROSSOVER.blocks(name, files, study['clock'])
        handoff = dict(blocks=blocks, **rates(blocks))
    return dict(parent=plan.adapter.PARENTS[name], training=arms, rows=rows, families=families,
                gates=shared_results.gate_times(study), handoff=handoff)


def report(attempt, controller=None):
    result = group_results.grouped_report(
        attempt, controller, plan, protocol(), detail,
        'Diagonal interaction minus the ordinary policy. Both arms use shared PPO and ordinary credit. '
        'The handoff ratio compares 96 with 32 games remaining across both learners, excluding the '
        'first eight updates per lane. Interior rates exclude the first pair of each four-pair block.')
    for device in result['devices']:
        device['learner_cost'] = costs(device)
    if result['pooled'] is not None:
        result['pooled']['handoff'] = rates([r for d in result['devices'] for r in d['detail']['handoff']['blocks']])
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
