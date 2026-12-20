"""E542. Audit four long Scratch continuations without loading any model.

From game/ run python -IB bench/neural/span_results.py ATTEMPT [--controller LOG].
The two streams on each device share an E475 endpoint and a development grid.
Each has its own training deals and a continuous two-pass optimization history.
"""
import argparse
from dataclasses import dataclass, replace
from functools import partial
import json
from pathlib import Path
import sys
from types import ModuleType

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bounded_replicates import SPAN_ROOT
from curve import family_effects
import curve_results as base
from dual_report import digest, require
import heads_replicates as heads
from ordered_curve_results import coverage
import ordered_learner
from queue_warm import PAST_SHA
from scorecard import FINAL, SIDES, TRANSFER, paired
import span_parents
import span_rate
from window_results import canonical


MID, ROUNDS = 120, 240
SEEDS = {'span-a': (769, 773), 'span-b': (787, 797)}
REGISTRATIONS = '533c571480d8d364e5c951900c397ed93a82ad1ee8e3e28e6c138fae88d1da09'
GROUPS = {**{k: (k,) for k in FINAL}, 'transfer': TRANSFER, 'medium+guarded': ('medium', 'guarded')}


@dataclass(frozen=True)
class Continuation:
    """Inputs that differ between the two 240-update protocols."""
    root: str
    seeds: dict
    parents: ModuleType
    rate: ModuleType
    origin: str


SPAN = Continuation(SPAN_ROOT, SEEDS, span_parents, span_rate, 'the standard-rate E475 endpoint')


def protocol():
    import span_plan as plan
    return checked_protocol(plan, SPAN, REGISTRATIONS)


def checked_protocol(plan, study, registrations):
    parents = study.parents.PARENTS
    require(plan.TARGET.name == study.root and (plan.MID, plan.ROUNDS) == (MID, ROUNDS)
            and list(plan.SEEDS.items()) == list(study.seeds.items()) and study.rate.SEEDS == study.seeds
            and study.rate.BASE == 3e-6 and plan.REGISTRATIONS == registrations
            and study.rate.PARENTS == parents and set(parents) == set(study.seeds)
            and plan.PARENTS == {job: p['checkpoint'] for job, p in parents.items()}
            and set(plan.WORKLOADS) == {f'{name}-{i}' for name in study.seeds for i in (0, 1)}
            and len({*plan.WORKLOADS.values(), *(p['workload'] for p in parents.values())}) == 6,
            'Changed span streams, schedules or parent assignments')
    for module in (study.rate, study.parents, ordered_learner):
        path = Path(module.__file__)
        key = 'warm_rate.py' if module is study.rate else path.name
        require(digest(path.read_bytes().replace(b'\r\n', b'\n')) == plan.SCRIPTS[key],
                'Changed span rate, source or ordered PPO verifier')
    return replace(base.HORIZON, root=study.root, key='sample', exe=plan.EXE, rounds=ROUNDS,
                   seeds=plan.SEEDS, arms={k: {} for k in base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def commitments(job, files, hashes, manifest, *, study=SPAN):
    """Bind the independent restore check to the bytes used for all five panels."""
    paths = set(base.panel_paths(MID, ROUNDS).values())
    require(job['name'] in study.seeds and job['args'][2:4] == ['--window-curve', str(ROUNDS)]
            and {k for k in hashes if k.endswith('.pt')} == paths
            and all(hashes[k] != digest(b'') for k in paths), 'Unexpected span terminal checkpoints')
    markers, omitted = {}, {}
    for lane in base.LANES:
        for i in range(ROUNDS):
            stem = f'{lane}/{i:04d}'
            marker, weight = stem+'.ready.json', stem+'.pt'
            require(marker in files and digest(files[marker]) == hashes.get(marker), 'Missing or changed marker')
            markers[stem] = hashes[marker]
            row = json.loads(files[marker])
            sha = row['files']['.pt']
            require(isinstance(sha, str) and len(sha) == 64 and set(sha) <= set('0123456789abcdef')
                    and sha != digest(b'') and [r['iteration'] for r in row['log'] if 'iteration' in r] == [i],
                    stem+' invalid policy receipt')
            if weight in paths:
                require(hashes[weight] == sha, stem+' changed scored checkpoint')
            else:
                omitted[weight] = sha
    raw = canonical(dict(version=2, count=2*ROUNDS, rounds=ROUNDS, mid=MID, terminal=True,
                         job_sha256=digest(canonical(job)), initial=hashes['scratch.pt'],
                         markers=markers, omitted=omitted))
    require(canonical(manifest) == raw == files.get('window.json') and digest(raw) == hashes.get('window.json'),
            'Changed span job, progress or checkpoint commitments')
    return omitted


def terminal(path, job, files, hashes):
    import span_window
    return commitments(job, files, hashes, span_window.validate(path, job, terminal=True))


def detail(files, panels, *, name, study=SPAN):
    """Count ordered AdamW steps from the inherited optimizer through both panels."""
    parent = study.parents.PARENTS[name]
    training = {}
    require(files['lane0-workload.json'] != files['lane1-workload.json'], 'Repeated span workload')
    for lane, seed in zip(base.LANES, study.seeds[name], strict=True):
        expected = study.rate.assignment(seed, lane, digest(files[lane+'-workload.json']))
        require(expected['parent'] == parent and expected['rate'] == 3e-6, 'Wrong span assignment')
        age = parent['adam_steps']
        steps = {'0': age}
        for i in range(ROUNDS):
            log = json.loads(files[f'{lane}/{i:04d}.ready.json'])['log']
            timer = log[-1]
            require(timer.get('warm_rate') == expected and timer['effective_lr'] == 3e-6
                    and not any('warm_rate' in r for r in log[:-1])
                    and not any({'runner_critic', 'rotation', 'block_sample'} & r.keys() for r in log),
                    'Changed span assignment, prefix or training rule')
            age += sum(p['backward'] for p in timer['ordered_ppo']['passes'])
            if i+1 in (MID, ROUNDS):
                steps[str(i+1)] = age
        endpoint, start = panels[f'{lane}-{ROUNDS}'][1], panels['direct'][1]
        families = {seat: {k: family_effects(endpoint, start, seat, GROUPS[k])
                           for k in ('hard', 'medium+guarded')} for seat in SIDES}
        training[lane] = dict(seed=seed, workload=expected['workload'], adam_steps=steps, families=families)
    controls = {seat: {group: paired(panels['direct'][1], seat, opponents)['hard_wins']
                       for group, opponents in GROUPS.items()} for seat in SIDES}
    return dict(parent=parent, training=training, hard_control=controls)


def summarize(devices, *, study=SPAN):
    a, b = devices
    games = 432*ROUNDS
    require(all((d['slot'], d['job'], d['seeds']) == (i, name, seeds)
                and d['initial'] == study.parents.PARENTS[name]['checkpoint']
                for i, (d, (name, seeds)) in enumerate(zip(devices, study.seeds.items(), strict=True)))
            and all(len({o[k] for d in devices for o in d['openings'].values()}) == 4
                    for k in ('rollout', 'actions', 'behavior'))
            and all(a['controls'][k] != b['controls'][k] for k in FINAL)
            and len({PAST_SHA, *(sha for d in devices for group in ('measured', 'omitted_commitments')
                                 for sha in d['window'][group].values())}) == 1+2*(1+2*ROUNDS),
            'Changed parent, repeated checkpoint, reused stream or repeated grid')
    for d in devices:
        for lane in base.LANES:
            steps = d['detail']['training'][lane]['adam_steps']
            require(d['training'][lane]['games'] == games and steps['0'] < steps['120'] < steps['240']
                    and steps['240'] - steps['0'] == d['coverage'][lane]['backward'],
                    'Incomplete stream or inconsistent AdamW age')
    pooled = None
    if not any(d['resumed'] for d in devices):
        seconds = sum(d['totals']['seconds'] for d in devices)
        count = sum(d['totals']['games'] for d in devices)
        require(count == 4*games, 'Wrong pooled count')
        decisions = sum(lane['decisions'] for d in devices for lane in d['training'].values())
        pooled = dict(games=count, gpu_seconds=seconds, games_per_gpu_hour=count*3600/seconds,
                      decisions=decisions, decisions_per_gpu_second=decisions/seconds,
                      through_panels_gpu_seconds=sum(d['totals']['through_panels_s'] for d in devices))
    summary = []
    for seat in SIDES:
        for group, opponents in GROUPS.items():
            rows = [r for d in devices for r in d['rows'] if (r['seat'], r['opponent']) == (seat, group)]
            require([r['seed'] for r in rows] == [s for pair in study.seeds.values() for s in pair]
                    and all(r['games'] == 144*len(opponents) for r in rows), 'Incomplete span comparison')
            wins = {k: sum(r[k] for r in rows) for k in ('direct', 'at120', 'at240')}
            n = sum(r['games'] for r in rows)
            summary.append(dict(seat=seat, opponent=group, games=n, **wins,
                                hard_control=2*sum(d['detail']['hard_control'][seat][group] for d in devices),
                                from_direct_pp=100*(wins['at240']-wins['direct'])/n,
                                late_pp=100*(wins['at240']-wins['at120'])/n, by_seed_pp=[r['pp'] for r in rows]))
    return dict(devices=devices, pooled=pooled, summary=summary, games_per_seed={'120': 432*MID, '240': games},
                note=f'Additional games after {study.origin}. pp compares update 240 to 120. '
                     'Each device shares its grid between two streams. Direct and Hard controls count twice '
                     'in summary. Family effects compare 240 to the parent. Paired intervals are within '
                     'seed only. Pooled training excludes evaluation '
                     'and is omitted on restart. AdamW age is inferred from the parent and ordered backward '
                     'passes. Each archive measures five checkpoints and retains 476 commitments.')


def report(attempt, controller=None):
    import span_plan as plan
    return read(attempt, controller, plan, protocol(), SPAN, terminal)


def read(attempt, controller, plan, spec, study, validator):
    jobs, pins = heads.plan(attempt.parent, study=spec)
    require(all(pins[j['args'][7]] == PAST_SHA for j in jobs), 'Wrong frozen Past reference')
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    return summarize([base.device(attempt, j, receipts[j['name']], i, pins, plan, spec,
                                  scripts=plan.SCRIPTS, coverage=partial(coverage, rounds=ROUNDS),
                                  window_check=validator, detail=partial(detail, name=j['name'], study=study))
                      for i, j in enumerate(jobs)], study=study)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
