"""Verify two E465 Scratch forks independently of the workers. No model loads."""
import argparse
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_mix
import curve_results as base
from dual_report import digest, require
import heads_replicates as heads
import mix_plan as plan
from ordered_curve_results import coverage
import ordered_learner
from scorecard import FINAL
from tail_results import contrasts
import window_results


def protocol():
    require(plan.ROUNDS == 40 and list(plan.SEEDS.items()) == [('mix-a', (659, 659)), ('mix-b', (661, 661))]
            and plan.TREATMENT == {'mix-a': 1, 'mix-b': 0}
            and all(plan.WORKLOADS[k+'-0'] == plan.WORKLOADS[k+'-1'] for k in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2, 'Unexpected credit arms')
    for module in (actor_mix, ordered_learner):
        p = Path(module.__file__)
        require(digest(p.read_bytes().replace(b'\r\n', b'\n')) == plan.SCRIPTS[p.name],
                'Changed credit or ordered PPO verifier')
    return replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS,
                   seeds=plan.SEEDS, arms={k: {} for k in base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def training(files, slot, rounds):
    """The actor treatment starts after collection. Round zero must match through ordinary credit."""
    require(slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Unmatched credit schedules')
    initial = None
    report = {}
    for arm, lane in zip(('control', 'mix'), (base.LANES[slot], base.LANES[1-slot]), strict=True):
        logs = []
        for i in range(rounds):
            key = f'{lane}/{i:04d}'
            log = json.loads(files[key+'.ready.json'])['log']
            update, = (r for r in log if 'iteration' in r)
            require(update['iteration'] == i and not any('actor_mix' in r for r in log if r is not update),
                    'Unexpected mix annotation')
            raw = actor_mix.check(update, arm == 'mix')
            info = update['actor_mix']
            if i == 0:
                proof = (raw, update['rollout_sha256'], files[key+'.choices.json'],
                         tuple(json.loads(files[key+'.audit.json'])['checked']),
                         {k: v for k, v in info.items() if k != 'enabled'})
                if initial is None:
                    initial = proof
                require(proof == initial, 'Changed opening decisions, verification or pre-treatment inputs')
            logs.append(info)
        sums = {k: sum(r[k] for r in logs) for k in ('runner_rows', 'voluntary', 'changed', 'flips',
                                                     'active_games', 'base_squared', 'mixed_squared')}
        report[arm] = dict(lane=lane, **sums, rms_ratio=(sums['mixed_squared']/sums['base_squared'])**.5)
    return report


def detail(files, panels, *, slot):
    rows = list(contrasts(panels, base.LANES[slot], base.LANES[1-slot]))
    for row in rows:
        row['mix'] = row.pop('tail')
        row['mix_caps'] = row.pop('tail_caps')
    return dict(training=training(files, slot, plan.ROUNDS), rows=rows)


def summarize(devices):
    return matched_summary(devices, plan.SEEDS,
                           'Opening behavior is the original unmodified PPO input digest. Each comparison is mix '
                           'minus control. Paired intervals cluster by opening within each grid. Development only. '
                           'Training excludes panels and restarted clocks. RMS compares voluntary Runner advantages '
                           'before and after the transform on the same trajectories, hypothetical for controls.')


def matched_summary(devices, seeds, note):
    """Summarize two opposite-order pairs with matched rollouts before the first update."""
    a, b = devices
    require(all((d['slot'], d['job'], d['seeds']) == (i, name, seeds[name])
                for i, (d, name) in enumerate(zip(devices, seeds, strict=True)))
            and a['initial'] == b['initial']
            and len({v for d in devices for key in ('midpoints', 'endpoints') for v in d[key].values()}) == 8
            and all(d['openings']['lane0'] == d['openings']['lane1'] for d in devices)
            and all(a['openings']['lane0'][k] != b['openings']['lane0'][k]
                    for k in ('rollout', 'actions', 'behavior'))
            and all(a['controls'][k] != b['controls'][k] for k in FINAL),
            'Changed transfer, training pair, checkpoint or opening grid')
    pooled = None
    if not any(d['resumed'] for d in devices):
        seconds = sum(d['totals']['seconds'] for d in devices)
        count = sum(d['totals']['games'] for d in devices)
        decisions = sum(lane['decisions'] for d in devices for lane in d['training'].values())
        pooled = dict(games=count, gpu_seconds=seconds, games_per_gpu_hour=count*3600/seconds,
                      decisions=decisions, decisions_per_gpu_second=decisions/seconds)
    summary = []
    for x, y in zip(a['detail']['rows'], b['detail']['rows'], strict=True):
        columns = ('update', 'seat', 'opponent', 'games')
        require(all(x[k] == y[k] for k in columns), 'Unmatched evaluation comparisons')
        summary.append(dict(update=x['update'], seat=x['seat'], opponent=x['opponent'],
                            by_grid_pp=[x['pp'], y['pp']], mean_pp=(x['pp']+y['pp'])/2))
    return dict(devices=devices, pooled=pooled, summary=summary, games_per_arm={'16': 6912, '40': 17280},
                note=note)


def report(attempt, controller=None):
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    return summarize([base.device(attempt, j, receipts[j['name']], i, pins, plan, spec,
                                  scripts=plan.SCRIPTS, coverage=coverage, window_check=window_results.terminal,
                                  matched=True, detail=partial(detail, slot=i)) for i, j in enumerate(jobs)])


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('attempt', type=Path)
    p.add_argument('--controller', type=Path)
    args = p.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
