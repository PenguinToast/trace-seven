"""Read equal, verified GPU prefixes without replay or model loads."""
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
import group_clock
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


def measure(markers, *, shared=False):
    """Markers alternate by learner. Only the two PPO passes are serialized across learners."""
    live, allocated = Counter(), Counter()
    elapsed = ppo = 0.
    games = decisions = 0
    require(markers and len(markers) % 2 == 0, 'Expected equal learner budgets')
    for i, marker in enumerate(markers):
        log = marker['log']
        if shared:
            import shared_epoch
            shared_epoch.verify(log)
        else:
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
    result = dict(games=games, decisions=decisions, wall_s=elapsed, games_h=3600*games/elapsed,
                  decisions_s=decisions/elapsed, ppo_s_per_update=ppo/len(markers),
                  target_s_per_update=3600*games/len(markers)/100_000)
    if shared:
        # Logical padding overcounts shared projections. Measure completed
        # choices per PPO second in each lane instead of estimating MACs.
        return dict(result, arms=arm_rates(markers))
    dense = sum(allocated[k]*c for k, c in MACS.items())
    unused = allocated - live
    padding = {k: unused[k]*c/dense for k, c in MACS.items()}
    # The unused tail is part of action padding. Live KV is useful work.
    return dict(result,
                live=live, allocated=allocated, padding_share=padding, all_padding=sum(padding.values()),
                unused_tail=unused['actions']*TAIL/dense,
                live_kv=(live['board'] + live['actions'])*KV/dense)


def arm_rates(markers):
    arms = {}
    for lane in (0, 1):
        rows = markers[lane::2]
        flags = {m['log'][-1]['shared']['enabled'] for m in rows}
        require(len(flags) == 1, 'Changed learning arm')
        key = 'shared' if flags.pop() else 'ordinary'
        require(key not in arms, 'Expected opposite learning arms')
        seconds = sum(sum(m['log'][-1]['epochs_s']) for m in rows)
        choices = sum(m['log'][-4]['decisions'] for m in rows)
        arms[key] = dict(lane=lane, updates=len(rows), choices=choices, ppo_s=seconds,
                         ppo_s_per_update=seconds/len(rows), choices_per_s=choices/seconds)
    return arms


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


def primary_costs(files, markers):
    """Reconstruct the primary Rust dispatch. Charge retries only in the enclosing wall clock."""
    from native_dispatch import dispatch
    from statistics import median

    costs = Counter()
    calls = []
    minimum_calls = affected = 0
    fields = ('read_s', 'pack_s', 'inference_s', 'sample_record_s')
    require(markers and len(markers) % 2 == 0, 'Expected paired updates')
    for slot in (0, 1):
        lane = f'lane{slot}'
        lines = iter(files[lane+'.log'].splitlines())
        for i, marker in enumerate(markers[slot::2]):
            stem = f'{lane}/{i:04d}'
            row = json.loads(next(lines))
            require(row.keys() == {'arena'}, 'Missing primary arena')
            arena = row['arena']
            line = json.loads(next(lines))
            # Each repair has its own arena record. Never borrow its batch
            # size or count its choices as a second accepted training game.
            while 'arena' in line:
                line = json.loads(next(lines))
            log = marker['log']
            require([line] + [json.loads(next(lines)) for _ in log[1:]] == log
                    and log[-4]['iteration'] == i, 'Wrong update in actor log')
            tape = next(files[stem+ext] for ext in ('.provisional.json', '.disputed.json', '.choices.json')
                        if stem+ext in files)
            lengths = [len(t) for t in json.loads(tape)]
            batches = dispatch(lengths, 384)
            require(arena['games'] == len(lengths) == log[-4]['games'] == 432
                    and arena['workers'] == 1 and arena['parallel'] == 384
                    and (arena['batches'], arena['neural_steps'], arena['max_batch'])
                    == (len(batches), sum(batches), max(batches)), 'Wrong primary dispatch')
            calls.extend(batches)
            # Regardless of slot count and refill order, a single episode
            # needs one serial inference per observation on its fixed tape.
            minimum_calls += max(lengths)
            affected += int(len(batches) > max(lengths))
            for key in (*fields, 'overlap_work_s', 'seconds', 'upload_bytes', 'readback_bytes'):
                value = arena[key]
                require(type(value) in (float, int) and math.isfinite(value) and value >= 0, 'Invalid actor cost')
                costs[key] += value
            require(0 < arena['seconds'] <= log[0]['native_s']+.0001
                    and sum(arena[k] for k in fields) <= arena['seconds']+.0003
                    and arena['overlap_work_s'] <= arena['inference_s']+.0001, 'Invalid primary timing')
    small = [b for b in calls if b < 64]
    return dict(primary_rows=sum(calls), calls=len(calls), mean_rows=sum(calls)/len(calls), median_rows=median(calls),
                calls_at_432_slots=minimum_calls, rounds_shortened_at_432=affected,
                calls_below_64=len(small), rows_below_64=sum(small), mean_per_update={
                    k: v/len(markers) for k, v in costs.items()})


def device(attempt, job, spec, updates, *, study=span_results.SPAN, plan=span_plan, actors=False):
    name = job['name']
    shared = spec.root == group_clock.SHARED_RETRY
    require(spec.root == plan.TARGET.name == study.root == attempt.parent.name
            and name in study.seeds, 'Wrong training study')
    files, manifest, sha = published_window.read(attempt, job)
    require(0 < updates <= manifest['count'] and updates % 2 == 0, 'Need a published even prefix')
    markers = [None]*updates
    for slot, seed in enumerate(study.seeds[name]):
        # Matched E763 learners both use slot zero's deal stream. Their
        # treatment assignments still follow their physical lane.
        lane, label = f'lane{slot}', f'{name}-{0 if shared else slot}'
        schedule = curve_results.schedule(files[lane+'-workload.json'], label, plan, spec)
        rate = plan.adapter if shared else study.rate
        expected = rate.assignment(seed, lane, plan.WORKLOADS[label])
        for step in range(updates//2):
            stem = f'{lane}/{step:04d}'
            matched_play.recovered(files, stem, schedule[step])
            marker = json.loads(files[stem+'.ready.json'])
            require(marker['log'][-1]['warm_rate'] == expected, 'Changed parent, rate or deals')
            markers[2*step + slot] = marker
        del schedule
    result = dict(archive=sha, updates=updates, **measure(markers, shared=shared))
    if actors:
        result['actors'] = primary_costs(files, markers)
    if study is not span_results.SPAN:
        result['mean_phase_s'] = phases(markers)
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--updates', type=int, required=True, help='saved updates per device')
    suites = parser.add_mutually_exclusive_group()
    suites.add_argument('--range', action='store_true', help='Read E712 with its own signed parent and schedules')
    suites.add_argument('--shared', action='store_true', help='Compare E763 arms, excluding panel costs')
    parser.add_argument('--actors', action='store_true', help='Measure the primary Rust dispatch against the original tapes')
    args = parser.parse_args()
    if args.shared:
        import shared_retry_plan as plan
        protocol = study = curve_results.study_for(plan.TARGET)
    elif args.range:
        import range_plan as plan
        import range_results
        protocol, study = range_results.protocol(), range_results.RANGE
    else:
        plan, protocol, study = span_plan, span_results.protocol(), span_results.SPAN
    jobs, _ = heads_replicates.plan(args.attempt.parent, study=protocol)
    print(json.dumps({j['name']: device(args.attempt, j, protocol, args.updates, study=study, plan=plan,
                                       actors=args.actors)
                      for j in jobs}, indent=2))
