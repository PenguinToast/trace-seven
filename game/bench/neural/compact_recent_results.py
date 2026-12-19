"""Check E383 paired memory results from local terminal archives without loading weights."""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
import compact_recent_plan as plan
from dual_report import digest, require
from duplex_evidence import _recovery
import heads_replicates as heads
from link_replicates import points
from panel_pair_results import _hits, checked_panel, inputs
from scorecard import FINAL


PROTOCOL = replace(plan.HORIZON, root=plan.TARGET.name, key='recent', exe=plan.EXE, rounds=32,
                   seeds={k: v[0] for k, v in plan.PAIRS.items()}, manifest=plan.PLAN, launch=plan.LAUNCH,
                   arms={'control': {'resumable': True}, 'recent': {'resumable': True, 'recent_seed': 319}})
CHECKPOINTS = (8, 16, 32)


def training(files, hashes, queue, study, order, specs, seed, protocol=PROTOCOL, checkpoints=CHECKPOINTS):
    require(tuple(study['performance']) == order and type(study['resumed']) is bool,
            'Changed training order or missing restart status')
    runs, opening, clocks = {}, {}, {}
    seen = {hashes['scratch.pt'], queue['parent'], queue['past']}
    for arm in order:
        perf = study['performance'][arm]
        stats, first = bounded.training(files, hashes, queue, arm, perf, specs, seed, protocol=protocol)
        runs[arm], opening[arm] = stats, first
        keys = [f'{arm}/{i:04d}' for i in range(len(specs))]
        for ext in ('.pt', '.ready.json'):
            require({k for k in hashes if k.startswith(arm+'/') and k.endswith(ext)}
                    == {k+ext for k in keys}, arm+' unexpected artifacts')
        clocks[arm] = {}
        for n, (key, spec) in enumerate(zip(keys, specs, strict=True), 1):
            row = json.loads(files[key+'.ready.json'])
            verified, = (r for r in row['log'] if 'verified' in r)
            _recovery(files, key, spec, verified)
            sha = hashes[key+'.pt']
            require(sha not in seen, key+' repeated weights')
            seen.add(sha)
            if n in checkpoints:
                clocks[arm][n] = row['wall_s']
        require(clocks[arm][protocol.rounds] == stats['wall_s'] and
                (study['resumed'] or stats['segments'] == 1), arm+' inconsistent wall time')
    require(opening[protocol.treatment] == opening['control'], 'Changed shared behavior, actions or audit')
    return runs, clocks, {k: opening['control'][k] for k in ('rollout', 'actions', 'behavior', 'decisions')}


def compare(panels, n, recorded, clocks, resumed, protocol=PROTOCOL):
    direct = panels['direct']
    name = protocol.treatment
    arms = {a: panels[f'{a}-{n}'] for a in protocol.arms}
    expected = {a: list(heads.compare(direct, p)) for a, p in arms.items()}
    expected['paired'] = list(heads.compare(arms['control'], arms[name]))
    require(expected == recorded, 'Inconsistent paired games or reported change')
    gains = {a: list(heads.compare(direct, p, field=True)) for a, p in arms.items()}
    for i, diff in enumerate(heads.compare(arms['control'], arms[name], field=True)):
        hourly = None if resumed else {a: 360000 * rows[i]['delta'] / clocks[a][n] for a, rows in gains.items()}
        yield dict(rounds=n, starts=n*432, seat=diff['seat'], opponent=diff['opponent'], games=diff['games'],
                   initial=gains['control'][i]['before'], control=diff['before'], **{name: diff['after']},
                   **points(diff), change_from_initial_pp_per_training_hour=hourly)


def trial(attempt, job, sha, slot, pins, *, experiment=plan, protocol=PROTOCOL, checkpoints=CHECKPOINTS,
          scripts=None, check_arm=None):
    name, cache = job['name'], {}
    seed, order = experiment.PAIRS[name]
    files, hashes = heads.read_archive(attempt/(name+'.tar.gz'), job, sha, cache_hashes=cache, extended=True)
    queue, exp, study = (json.loads(files[k+'.json']) for k in ('queue', 'experiment', 'study'))
    code = {} if scripts is None else dict(worker=scripts['native.py'], trial=scripts['native_trial.py'])
    specs = inputs(name, slot, job['args'], queue, exp, files, hashes, pins, seed, order,
                   protocol, experiment.WORKLOADS, **code)
    registrations = json.dumps([r['pairs'] for r in specs], separators=(',', ':')).encode()
    require(digest(registrations) == experiment.REGISTRATIONS and len(cache) == len(FINAL)
            and set(study['changes']) == set(map(str, checkpoints)), 'Changed registrations, cache or panels')
    runs, clocks, first = training(files, hashes, queue, study, order, specs, seed, protocol, checkpoints)
    if check_arm:
        for arm in order:
            check_arm(arm, study['performance'][arm], runs[arm], files, protocol)
    paths = {'direct': 'scratch.pt'}
    paths.update({f'{arm}-{n}': f'{arm}/{n-1:04d}.pt' for arm in order for n in checkpoints})
    hits = {label: _hits(files, label, first='direct') for label in paths}
    panels = {label: checked_panel(files, cache, queue, label, queue['args'][0]+'/'+path, hashes[path], protocol)
              for label, path in paths.items()}
    deals = panels['direct'][1]
    require(len(deals) == len({tuple(d.families) for d in deals}) == 144
            and all(len({d.families[i] for d in deals}) == 12 for i in (0, 1)), 'Incomplete family grid')
    rows = [r for n in checkpoints for r in compare(
        panels, n, study['changes'][str(n)], clocks, study['resumed'], protocol)]
    return dict(name=name, seed=seed, order=order, archive=sha, resumed=study['resumed'], training=runs,
                opening=first, seconds=clocks, rows=rows, controls=panels['direct'][0]['controls'], hits=hits,
                capped={k: sum(len(d.capped) for d in games) for k, (_, games) in panels.items()},
                checkpoints={k: hashes[p] for k, p in paths.items()})


def report(attempt, controller=None):
    jobs, pins = heads.plan(attempt.parent, study=PROTOCOL)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=PROTOCOL)
    a, b = [trial(attempt, j, receipts[j['name']], i, pins) for i, j in enumerate(jobs)]
    require(a['checkpoints']['direct'] == b['checkpoints']['direct']
            and a['opening']['rollout'] != b['opening']['rollout']
            and all(a['controls'][k] != b['controls'][k] for k in FINAL), 'Unmatched parent or repeated seed')
    primary = []
    for run in (a, b):
        result, = [row for row in run['rows'] if row['rounds'] == 32 and row['seat'] == 'runner'
                   and row['opponent'] == 'medium+guarded']
        primary.append(result['pp'])
    return dict(repeats=[a, b], runner_medium_guarded_pp=primary, mean_pp=sum(primary)/2,
                note='Paired intervals cover deals within each seed. Training clocks exclude panels. '
                     'Resumed experiments omit hourly comparisons.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
