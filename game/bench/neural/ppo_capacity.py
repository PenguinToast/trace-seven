"""Measure padding on an equal prefix of both E542 or E712 devices without replay or model loads."""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results
from dual_report import require
import heads_replicates
import matched_play
import ordered_learner
import published_window
import span_plan
import span_results


# Compact-9, two cross reads and one latent self-attention block. Count
# dense forward multiply-accumulates only. Exclude the per-batch print
# table, normalization, softmax, gathers, link reductions and backward.
W, T = 192, 8
KV = 4*W*W                    # two K,V projections per board or action slot
TAIL = 9*W*W + 2*W            # readout FF and policy after attention
MACS = dict(
    # State, prior, three blocks, readout KV, GRU, context, value and 14 changes.
    steps=(10 + 34*T)*W*W + (48 + 2 + 14)*W + 2*T*T*W,
    board=28*W + 2*W*(W//4) + W + KV + 4*T*W,
    actions=32*W + 2*W*W + KV + 4*T*W + 2*W*W + 2*T*W + TAIL,
)


def measure(markers):
    """Markers alternate by learner. Only the two PPO passes are serialized across learners."""
    live, allocated = Counter(), Counter()
    elapsed = ppo = 0.
    games = decisions = 0
    require(markers and len(markers) % 2 == 0, 'Expected equal learner budgets')
    for i, marker in enumerate(markers):
        log = marker['log']
        ordered_learner.verify(log)
        update, timer = log[-4], log[-1]
        require(update['iteration'] == i//2 and update['teacher_free'] is True and update['games'] == 432
                and all('change_loss' in row['ppo'] and 'belief_brier' not in row['ppo']
                        for row in log[-3:-1]), 'Unexpected learner or loss')
        duration = timer['epochs_s']
        wall = marker['wall_s']
        require(marker['segment'] == markers[0]['segment'] and math.isfinite(wall)
                and len(duration) == 2 and all(t > 0 for t in duration)
                and sum(duration) <= wall - elapsed, 'Expected uninterrupted alternating PPO')
        elapsed = wall
        ppo += sum(duration)
        games += update['games']
        decisions += update['decisions']
        for row in log[-3:-1]:
            for key, counts in row['ppo']['padding'].items():
                live[key] += counts['live']
                allocated[key] += counts['allocated']
    dense = sum(allocated[k]*c for k, c in MACS.items())
    unused = allocated - live
    padding = {k: unused[k]*c/dense for k, c in MACS.items()}
    # The unused tail is part of action padding. Live KV is useful work.
    return dict(games=games, decisions=decisions, wall_s=elapsed, games_h=3600*games/elapsed,
                decisions_s=decisions/elapsed, ppo_s_per_update=ppo/len(markers),
                target_s_per_update=3600*games/len(markers)/100_000,
                live=live, allocated=allocated, padding_share=padding, all_padding=sum(padding.values()),
                unused_tail=unused['actions']*TAIL/dense,
                live_kv=(live['board'] + live['actions'])*KV/dense)


def phases(markers):
    """Mean process time per update. Collection and learning can overlap across lanes."""
    result = Counter()
    for marker in markers:
        log = marker['log']
        audit, = (r for r in log if 'verified' in r)
        timer = log[-1]
        pieces = dict(native=audit['native_s'], recovery=audit['recovery_s'], audit_wait=audit['audit_s'],
                      credit=timer['credit_s'], staging=timer['staging_s'], ppo=sum(timer['epochs_s']),
                      save=timer['save_s'])
        require(audit['verified'] == 432 and audit['streamed'] is True
                and all(math.isfinite(x) and x >= 0 for x in pieces.values())
                and abs(timer['rollout_s']+sum(pieces[k] for k in ('credit','staging','ppo','save'))
                        -timer['total_s']) < .01, 'Invalid training clock')
        pieces['other'] = timer['total_s'] - sum(pieces.values())
        require(abs(pieces['other']) < 1, 'Unexplained rollout time')
        result.update(pieces)
    return {k: v/len(markers) for k, v in result.items()}


def device(attempt, job, spec, updates, *, study=span_results.SPAN, plan=span_plan):
    name = job['name']
    require(spec.root == plan.TARGET.name == study.root and name in study.seeds, 'Wrong training study')
    files, manifest, sha = published_window.read(attempt, job)
    require(0 < updates <= manifest['count'] and updates % 2 == 0, 'Need a published even prefix')
    markers = [None]*updates
    for slot, seed in enumerate(study.seeds[name]):
        lane, label = f'lane{slot}', f'{name}-{slot}'
        schedule = curve_results.schedule(files[lane+'-workload.json'], label, plan, spec)
        expected = study.rate.assignment(seed, lane, plan.WORKLOADS[label])
        for step in range(updates//2):
            stem = f'{lane}/{step:04d}'
            matched_play.recovered(files, stem, schedule[step])
            marker = json.loads(files[stem+'.ready.json'])
            require(marker['log'][-1]['warm_rate'] == expected, 'Changed parent, rate or deals')
            markers[2*step + slot] = marker
        del schedule
    result = dict(archive=sha, updates=updates, **measure(markers))
    if study is not span_results.SPAN:
        result['mean_phase_s'] = phases(markers)
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--updates', type=int, required=True, help='saved updates per device')
    parser.add_argument('--range', action='store_true', help='Read E712 with its own signed parent and schedules')
    args = parser.parse_args()
    if args.range:
        import range_plan as plan
        import range_results
        protocol, study = range_results.protocol(), range_results.RANGE
    else:
        plan, protocol, study = span_plan, span_results.protocol(), span_results.SPAN
    jobs, _ = heads_replicates.plan(args.attempt.parent, study=protocol)
    print(json.dumps({j['name']: device(args.attempt, j, protocol, args.updates, study=study, plan=plan)
                      for j in jobs}, indent=2))
