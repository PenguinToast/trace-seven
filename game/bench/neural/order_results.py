"""Verify E521 paired Scratch batch orders without loading checkpoints.

From game/ run python -IB bench/neural/order_results.py ATTEMPT [--controller LOG].
"""
import argparse
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results as base
from dual_report import digest, require
import heads_replicates as heads
from index_replicates import sha256
from mix_results import matched_summary
import order_overlay
import order_plan as plan
from ordered_curve_results import coverage
import ordered_learner
import seat_order
from tail_results import contrasts
import window_results


def protocol():
    require(plan.TARGET.name == 'cloud-order-e521' and plan.ROUNDS == 40
            and plan.EXE == '.neural/progress-e518'
            and plan.SIM == 'a3861f7f9bbaf5ce5607b334a67c3d0e15d52ad61cd80d9fc9509492a96a90ae'
            and plan.SCRIPTS['learning.py'] == '9046ad674315f146b571ff20050564233dd230b34133e990ce3d44138acdff34'
            and plan.SCRIPTS['native.py'] == '353d235ebb84dfbb2eb60420378fa0efd2afa9142c9831e505bbee2bd3c760b2'
            and all(map(sha256, (plan.PLAN, plan.LAUNCH, plan.REFERENCE)))
            and list(plan.SEEDS.items()) == [('order-a', (733, 733)), ('order-b', (739, 739))]
            and plan.TREATMENT == {'order-a': 1, 'order-b': 0}
            and set(plan.WORKLOADS) == {f'{name}-{i}' for name in plan.SEEDS for i in (0, 1)}
            and all(plan.WORKLOADS[k+'-0'] == plan.WORKLOADS[k+'-1'] for k in plan.SEEDS)
            and len(set(plan.WORKLOADS.values())) == 2 and all(map(sha256, plan.WORKLOADS.values())),
            'Changed batch order protocol or schedules')
    for module in (order_overlay, seat_order, ordered_learner):
        path = Path(module.__file__)
        require(digest(path.read_bytes().replace(b'\r\n', b'\n')) == plan.SCRIPTS[path.name],
                'Changed batch order or ordered PPO verifier')
    return replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=plan.ROUNDS,
                   seeds=plan.SEEDS, arms={lane: {} for lane in base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def training(files, slot, rounds):
    """Match both shuffled passes on the first rollout, before any new games."""
    require(type(slot) is int and slot in (0, 1) and files['lane0-workload.json'] == files['lane1-workload.json'],
            'Unmatched order schedules')
    report, opening = {}, None
    for arm, lane in (('control', base.LANES[slot]), ('order', base.LANES[1-slot])):
        enabled = arm == 'order'
        passes = []
        for i in range(rounds):
            key = f'{lane}/{i:04d}'
            marker = json.loads(files[key+'.ready.json'])
            log = marker['log']
            require(log[-4]['iteration'] == i and sum('iteration' in r for r in log) == 1
                    and sum('ppo' in r for r in log) == 2
                    and not any({'actor_mix', 'runner_trace', 'tail_policy', 'tail_calls'} & r.keys()
                                for r in log),
                    'Changed update or unrelated treatment')
            proof = order_overlay.check(log, enabled, games=432)
            if i == 0:
                # The observed update order may differ. Membership, both baseline
                # and proposed orders, accepted actions and shuffle RNG must agree.
                common = (proof, files[key+'.choices.json'], json.loads(files[key+'.audit.json'])['checked'],
                          marker['shuffle'])
                if opening is None:
                    opening = common
                require(common == opening, 'Changed opening actions, verification, credit or PPO shuffles')
            passes.extend(r['ppo']['seat_order'] for r in log[-3:-1])
        require(len({r['membership_sha256'] for r in passes}) == 2*rounds,
                'Repeated shuffled block evidence')
        eligible = sum(n > 0 for r in passes for _, n in r['counts'][:r['blocks']//seat_order.FULL])
        moved = sum(r['moved'] for r in passes)
        # Each digest commits to the fixed-width, chronological series of
        # validated SHA-256 values, including both passes of every update.
        commitments = {k: digest(b''.join(bytes.fromhex(r[k]) for r in passes))
                       for k in ('baseline_sha256', 'interleaved_sha256', 'used_sha256')}
        require(0 < moved <= eligible
                and commitments['baseline_sha256'] != commitments['interleaved_sha256']
                and commitments['used_sha256'] == commitments['interleaved_sha256' if enabled else 'baseline_sha256'],
                'Incomplete order treatment')
        report[arm] = dict(lane=lane, passes=len(passes), batches=sum(r['batches'] for r in passes),
                           eligible=eligible, moved=moved, moved_fraction=moved/eligible,
                           applied_moved=moved if enabled else 0,
                           opening_used_sha256=[r['used_sha256'] for r in passes[:2]], **commitments)
    return report


def detail(files, panels, *, slot):
    rows = list(contrasts(panels, base.LANES[slot], base.LANES[1-slot]))
    for row in rows:
        row['order'] = row.pop('tail')
        row['order_caps'] = row.pop('tail_caps')
    return dict(training=training(files, slot, plan.ROUNDS), rows=rows)


def summarize(devices):
    summary = matched_summary(devices, plan.SEEDS,
                              'Interleaved minus original batch order. Moved counts changed positions among '
                              'full batches with voluntary choices. They are hypothetical on controls. '
                              'Applied counts and used hashes reflect actual execution. Intervals cluster by '
                              'opening within each development grid. Hard is separate from transfer. '
                              'Training excludes panels and resumed clocks. No pooled interval across seeds.')
    for row, left, right in zip(summary['summary'], *(d['detail']['rows'] for d in devices), strict=True):
        row.update({k: left[k]+right[k] for k in ('games', 'control', 'order', 'gains', 'losses',
                                                  'control_caps', 'order_caps')})
        row['by_grid_paired95_pp'] = [left['paired95_pp'], right['paired95_pp']]
    return summary


def report(attempt, controller=None):
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    return summarize([base.device(attempt, job, receipts[job['name']], i, pins, plan, spec,
                                  scripts=plan.SCRIPTS, coverage=coverage, window_check=window_results.terminal,
                                  matched=True, detail=partial(detail, slot=i)) for i, job in enumerate(jobs)])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
