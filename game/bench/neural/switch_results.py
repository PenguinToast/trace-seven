"""E546. Verify the two backend switchbacks and four independent Scratch curves.

From game/ run python -IB bench/neural/switch_results.py ATTEMPT [--controller LOG] [--growth].
Only timing is compared by backend. Development outcomes belong to the
continuation as a whole. This reader never deserializes external model state.
"""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import family_effects
import curve_results as base
from dual_report import digest, require
import heads_replicates as heads
import ordered_actor
from ordered_curve_results import coverage
import ordered_learner
import ordered_submit
from queue_warm import PAST_SHA
from scorecard import FINAL, SIDES, paired
import span_parents
from span_results import GROUPS
import switch_clock
import switch_overlay
from window_results import terminal


ROOT = 'cloud-switch-e546'
MID, ROUNDS = 16, 40
SEEDS = {'switch-a': (809, 811), 'switch-b': (821, 823)}
PARENTS = {name: span_parents.PARENTS['span-'+name[-1]] for name in SEEDS}


def assignment(seed, arm, workload):
    require(type(seed) is int and arm in base.LANES, 'Invalid switch learner')
    matches = [k for k, pair in SEEDS.items() if pair[base.LANES.index(arm)] == seed]
    require(len(matches) == 1, 'Wrong switch seed or lane')
    return dict(parent=PARENTS[matches[0]].copy(), seed=seed, workload=workload, rate=3e-6)


def protocol():
    import switch_plan as plan
    require(plan.TARGET.name == ROOT and plan.ROUNDS == ROUNDS and switch_clock.ROUNDS == ROUNDS
            and list(plan.SEEDS.items()) == list(SEEDS.items()) and switch_overlay.SEEDS == SEEDS
            and plan.REGISTRATIONS == '231f7ed238f84cb266f8731afc5fd1f245af86e49094f93e0c93b94a3e4f971d'
            and plan.PARENTS == {k: p['checkpoint'] for k, p in PARENTS.items()}
            and set(plan.WORKLOADS) == {f'{job}-{i}' for job in SEEDS for i in (0, 1)}
            and len({*plan.WORKLOADS.values(), *(p['workload'] for p in PARENTS.values())}) == 6,
            'Changed switch deployment, independent workloads or parent states')
    for module in (span_parents, switch_overlay, ordered_actor, ordered_submit, ordered_learner):
        p = Path(module.__file__)
        raw = p.read_bytes().replace(b'\r\n', b'\n')
        if module is ordered_learner:
            raw = ordered_submit.inject(p.name, raw)
        require(digest(raw) == plan.SCRIPTS[p.name], 'Changed switch verifier '+p.name)
    source = Path(__file__).with_name('span_rate.py').read_bytes().replace(b'\r\n', b'\n')
    require(digest(plan.rate(source)) == plan.SCRIPTS['warm_rate.py'], 'Changed switch optimizer adapter')
    return replace(base.HORIZON, root=ROOT, key='sample', exe=plan.EXE, rounds=ROUNDS, seeds=plan.SEEDS,
                   arms={k: {} for k in base.LANES}, manifest=plan.PLAN, launch=plan.LAUNCH,
                   reference=plan.REFERENCE)


def _counters(graphs, proof, previous):
    """Stock logs only its own graphs. Fast counters survive stock periods."""
    if proof is None:
        replays, dynamic = graphs['replays'], graphs['dynamic']
        require(type(replays) is int and type(dynamic) is int and replays >= previous[1]
                and dynamic >= previous[2] and replays+dynamic > sum(previous[1:]),
                'Discontinuous stock actor counters')
        return [previous[0], replays, dynamic]
    require(proof['before'] == previous, 'Discontinuous combined actor counters')
    return [a+b for a, b in zip(previous, proof['frames'], strict=True)]


def training(files, name, lane):
    seed = SEEDS[name][base.LANES.index(lane)]
    expected = assignment(seed, lane, digest(files[lane+'-workload.json']))
    age = expected['parent']['adam_steps']
    steps, choices = {'0': age}, []
    modes = {k: dict(updates=0, decisions=0, ordered_decisions=0, batches=0, ppo_s=0.)
             for k in ('stock', 'combo')}
    segment = None
    for i in range(ROUNDS):
        marker = json.loads(files[f'{lane}/{i:04d}.ready.json'])
        log = marker['log']
        timer = log[-1]
        require(timer.get('warm_rate') == expected and timer['effective_lr'] == 3e-6
                and not any('warm_rate' in row for row in log[:-1])
                and not any({'runner_critic', 'rotation', 'block_sample'} & row.keys() for row in log),
                'Changed switch parent, workload or recipe')
        # Use the independently specified ABBA BAAB clock, even if a worker
        # and its verifier were both changed to agree on another schedule.
        combo = (switch_clock.ORDER[i//5] == 'combo') != (name == 'switch-b')
        proof = switch_overlay.verify(log, name, i)
        require(timer['ordered_submit']['queued'] is combo and (proof is not None) is combo,
                'Unexpected switch period')
        if i == 0 or marker['segment'] != segment:
            previous, segment = [0, 0, 0], marker['segment']
        previous = _counters(log[1], proof, previous)
        choices.append(log[-4]['decisions'])
        batches = sum(p['backward'] for p in timer['ordered_ppo']['passes'])
        age += batches
        if i+1 in (MID, ROUNDS):
            steps[str(i+1)] = age
        mode = modes['combo' if combo else 'stock']
        mode['updates'] += 1
        mode['decisions'] += choices[-1]
        mode['ordered_decisions'] += proof['ordered'][1] if combo else 0
        mode['batches'] += batches
        mode['ppo_s'] += sum(timer['epochs_s'])
    require(all(m['updates'] == 20 for m in modes.values()) and modes['combo']['ordered_decisions'] > 0,
            'Missing backend coverage')
    return dict(seed=seed, workload=expected['workload'], adam_steps=steps, choices=choices, modes=modes)


def detail(files, panels, *, name):
    require(files['lane0-workload.json'] != files['lane1-workload.json'], 'Repeated switch workload')
    runs = {lane: training(files, name, lane) for lane in base.LANES}
    direct = panels['direct'][1]
    for lane, run in runs.items():
        end = panels[f'{lane}-{ROUNDS}'][1]
        run['families'] = {seat: {k: family_effects(end, direct, seat, GROUPS[k])
                                  for k in ('hard', 'medium+guarded')} for seat in SIDES}
    controls = {seat: {group: paired(direct, seat, opponents)['hard_wins']
                       for group, opponents in GROUPS.items()} for seat in SIDES}
    return dict(parent=PARENTS[name], training=runs, hard_control=controls)


def summarize(devices, studies):
    a, b = devices
    require(all((d['slot'], d['job'], d['seeds']) == (i, name, seeds)
                and d['initial'] == PARENTS[name]['checkpoint'] and d['detail']['parent'] == PARENTS[name]
                for i, (d, (name, seeds)) in enumerate(zip(devices, SEEDS.items(), strict=True)))
            and all(len({o[k] for d in devices for o in d['openings'].values()}) == 4
                    for k in ('rollout', 'actions', 'behavior'))
            and len({run['workload'] for d in devices for run in d['detail']['training'].values()}) == 4
            and all(a['controls'][k] != b['controls'][k] for k in FINAL)
            and len({PAST_SHA, *(sha for d in devices for group in ('measured', 'omitted_commitments')
                                 for sha in d['window'][group].values())}) == 1+2*(1+2*ROUNDS),
            'Changed parent, repeated checkpoint, reused stream or repeated grid')
    for d in devices:
        for lane in base.LANES:
            run = d['detail']['training'][lane]
            steps = run['adam_steps']
            require(d['training'][lane]['games'] == 432*ROUNDS and steps['0'] < steps['16'] < steps['40']
                    and steps['40']-steps['0'] == d['coverage'][lane]['backward']
                    and sum(run['choices']) == d['training'][lane]['decisions'],
                    'Inconsistent games, decisions or optimizer history')
    pooled = timing = None
    if not any(d['resumed'] for d in devices):
        decisions = [[d['detail']['training'][lane]['choices'] for lane in base.LANES] for d in devices]
        timing = switch_clock.compare(studies, decisions)
        seconds = sum(d['totals']['seconds'] for d in devices)
        count = sum(d['totals']['games'] for d in devices)
        n = sum(lane['decisions'] for d in devices for lane in d['training'].values())
        require(count == 4*432*ROUNDS and all(abs(t['training']['seconds']-d['totals']['seconds']) < 1e-5
                                             for t, d in zip(timing['devices'], devices, strict=True)),
                'Wrong count or coordinator clock')
        pooled = dict(games=count, gpu_seconds=seconds, games_per_gpu_hour=count*3600/seconds,
                      decisions=n, decisions_per_gpu_second=n/seconds,
                      through_panels_gpu_seconds=sum(d['totals']['through_panels_s'] for d in devices))
    summary = []
    for seat in SIDES:
        for group, opponents in GROUPS.items():
            rows = [r for d in devices for r in d['rows'] if (r['seat'], r['opponent']) == (seat, group)]
            require([r['seed'] for r in rows] == [s for pair in SEEDS.values() for s in pair]
                    and all(r['games'] == 144*len(opponents) for r in rows), 'Incomplete switch comparison')
            wins = {k: sum(r[k] for r in rows) for k in ('direct', 'at16', 'at40')}
            n = sum(r['games'] for r in rows)
            summary.append(dict(seat=seat, opponent=group, games=n, **wins,
                                hard_control=2*sum(d['detail']['hard_control'][seat][group] for d in devices),
                                from_direct_pp=100*(wins['at40']-wins['direct'])/n,
                                late_pp=100*(wins['at40']-wins['at16'])/n, by_seed_pp=[r['pp'] for r in rows]))
    return dict(devices=devices, pooled=pooled, switch=timing, summary=summary,
                games_per_seed={'16': 432*MID, '40': 432*ROUNDS},
                note='Both backends trained every policy. Strength compares mixed continuations with their '
                     'E475 parents and update 40 with 16. The two lanes on each GPU share a development grid. '
                     'Direct and Hard controls count twice in summary. Intervals pair deals within seed. '
                     'Each archive measures five checkpoints and retains 76 commitments. AdamW age uses '
                     'verified backward counts. Timing excludes evaluation and is omitted after restart. '
                     'The interior excludes the first two and last two completions of each ten. Full periods include '
                     'startup and shutdown. Rates use complete GPU-seconds, including time outside overlap.')


def report(attempt, controller=None, *, growth=False):
    import switch_plan as plan
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    require([j['name'] for j in jobs] == list(SEEDS)
            and all(pins[j['args'][j['args'].index('--past')+1]] == PAST_SHA for j in jobs),
            'Wrong switch jobs or frozen Past reference')
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    devices, studies = [], []
    panels_by_job, midpoints = {}, {}
    for i, job in enumerate(jobs):
        name = job['name']

        def capture(files, panels):
            studies.append(json.loads(files['study.json']))
            if growth:
                panels_by_job[name] = panels
                midpoints[name] = max(json.loads(files[f'{lane}/{MID-1:04d}.ready.json'])['wall_s']
                                      for lane in base.LANES)
            return detail(files, panels, name=name)

        devices.append(base.device(attempt, job, receipts[name], i, pins, plan, spec, scripts=plan.SCRIPTS,
                                   coverage=coverage, window_check=terminal, detail=capture))
    result = summarize(devices, studies)
    if growth:
        import span_growth
        result['growth'] = span_growth.growth(result, panels_by_job, midpoints, study=sys.modules[__name__])
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    parser.add_argument('--growth', action='store_true', help='Pair both children and controls by opening')
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller, growth=args.growth), allow_nan=False))
