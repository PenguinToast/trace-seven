"""E953. Check E907 or E983's matched opening as soon as both lanes publish it.

Run forecast_progress.py ATTEMPT [--tempo] [--job NAME] on the operator. Read
only local, receipted snapshots. Never restore a model or signal a worker.
This checks the first joint update, not later learning or playing strength.
"""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
import check_handoff
import duplex_evidence
from dual_report import digest, require
from forecast_results import base, plan, protocol, worker
import published_window


def _opening(files, manifest, job, spec, scripts, *, study=None):
    if study is None:
        import forecast_results as study
    plan, worker = study.plan, study.worker
    forecast = plan.TARGET.name == 'cloud-forecast-e907'
    name = job['name']
    initial = spec.course.parents[name]['checkpoint']
    queue = json.loads(files['queue.json'])
    workloads = {f'{name}-{i}': digest(files[lane+'-workload.json']) for i, lane in enumerate(plan.LANES)}
    require(manifest['initial'] == queue['parent'] == initial and queue['args'] == job['args'][1:]
            and queue['simulator'] == plan.SIM and queue['past'] == plan.PAST_SHA
            and queue['worker'] == scripts['native.py'] and queue['trial'] == scripts['native_trial.py']
            and workloads.items() <= plan.WORKLOADS.items()
            and json.loads(files['experiment.json']) == dict(
                parent=initial, initial=initial, workloads=workloads, seeds=list(plan.SEEDS[name]),
                profile='v9-pass', teacher_free=True, simultaneous=True), name+' changed experiment')

    # Both schedules have the same signed digest. Parse the 40 rounds once.
    scheduled = base.schedule(files['lane0-workload.json'], name+'-0', plan, spec)[0]
    proofs = []
    for slot, lane in enumerate(plan.LANES):
        key, workload = lane+'/0000', lane+'-workload.json'
        seed = plan.SEEDS[name][slot]
        raw = files[key+'.ready.json']
        require(digest(raw) == manifest['markers'][key], 'Changed opening marker')
        row = json.loads(raw)
        hashes = {'experiment.json': digest(files['experiment.json']), 'scratch.pt': initial,
                  workload: workloads[f'{name}-{slot}']}
        identity, settings = bounded.worker(queue, hashes, lane, seed, protocol=spec, workload=workload)
        require(row['identity'] == identity and json.loads(files[lane+'/args.json']) == settings,
                key+' changed learner or settings')
        check_handoff._resume(row, key, 0, 'scratch')
        tag = worker.CROSSOVER.verify_marker(row, name, lane, 0)
        if forecast:
            require(tag['steps'] == tag['backwards'], key+' changed opening optimizer age')
        else:
            require('future_labels' not in row['log'][-1]
                    and not any('forecast' in p['ppo'] for p in row['log'][-3:-1]), 'Unexpected forecast supervision')
            worker.verify(row['log'])
        audit, *_, update, first, last, timer = row['log']
        bounded.check_boost_timer(timer, lane, 0, spec, seed=seed, workload=identity['workload'])
        epochs = [first['ppo'], last['ppo']]
        _, proof = bounded.checked_round(files, key, scheduled, update, audit, epochs)
        duplex_evidence._recovery(files, key, scheduled, audit)
        behavior = bounded.raw_behavior(spec, update, lane, epochs)
        recovery = {s: digest(files[key+s]) for s in (*check_handoff.OPTIONAL, *check_handoff.REPAIRS)
                    if key+s in files}
        expected = set()
        if len(audit['replayed']) > len(audit['disputed']):
            expected.update(('.provisional.json', '.retry.json'))
        if audit['disputed']:
            expected.update(('.disputed.json', '.disputes.json', '.referee.json'))
        require(recovery.keys() == expected, key+' unexpected repair evidence')
        # Match the terminal review. Exclude timing and post-gradient metrics
        # and weights. The two epoch shuffles must consume identical RNG.
        opening = bounded.first_round(proof, update, behavior, recovery, digest(files[key+'.json']), spec)
        if forecast:
            opening.update(future_labels=tag['labels'], steps=tag['steps'])
        else:
            opening['batches'] = timer['ordered_ppo']
        proofs.append(dict(opening, shuffle=row['shuffle']))

    left, right = proofs
    changed = sorted(k for k in left if left[k] != right[k])
    require(not changed, name+' unmatched opening fields '+', '.join(changed))
    if not forecast:
        return dict(status='matched', games=len(left['checked']), decisions=left['decisions'],
                    recovered=len(left['replayed']), behavior=left['behavior'],
                    steps=sum(p['backward'] for p in left['batches']['passes']),
                    fast=plan.LANES[plan.TREATMENT[name]])
    return dict(status='matched', games=len(left['checked']), decisions=left['decisions'],
                recovered=len(left['replayed']), head_steps=left['steps'], behavior=left['behavior'],
                menus=left['future_labels']['menus_sha256'], shared=plan.LANES[plan.TREATMENT[name]])


def progress(attempt, only=None, *, tempo=False):
    if tempo:
        import tempo_results as study
    else:
        import forecast_results as study
    plan = study.plan
    require(only is None or only in plan.SEEDS, 'Unknown matched job')
    spec = study.protocol()
    lines = (attempt/'campaign.log').read_text().splitlines()
    require(len(lines) >= 2 and lines[0] == f'dual plan {spec.root} {spec.launch}'
            and lines[1].startswith('attempt ') and re.split(r'[/\\]', lines[1][8:])[-1] == attempt.name
            and not any(s.startswith(('dual plan ', 'attempt ')) for s in lines[2:]), 'Wrong forecast campaign')
    _, course, scripts = plan._sealed(attempt.parent)
    spec = replace(spec, course=course)
    result = {}
    for job in plan.jobs():
        name = job['name']
        if only and name != only:
            continue
        result[name] = dict(status='waiting')
        path = attempt/(name+'.tar.gz')
        if path.exists():
            require(path.is_file() and not path.is_symlink(), 'Invalid forecast archive')
            files, manifest, sha = published_window.read(attempt, job)
            if manifest['count'] >= 2:
                result[name] = _opening(files, manifest, job, spec, scripts, study=study)
            result[name].update(archive=sha, markers=manifest['count'])
            del files
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--job')
    cli.add_argument('--tempo', action='store_true')
    args = cli.parse_args()
    print(json.dumps(progress(args.attempt, args.job, tempo=args.tempo), allow_nan=False))
