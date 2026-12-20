"""E834. Compare delayed Scratch conversion with the four E449 curves.

From game/ run python -IB bench/neural/late_results.py ATTEMPT. The operator
verifies committed results without deserializing weights. E833 authenticates
the early endpoints. The pinned E834 worker checks fresh AdamW ages.
"""
import argparse
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import family_effects
import curve_results as base
from dual_report import digest, require
import heads_replicates as heads
import late_comparison as early
import late_origins
import late_plan as plan
from ordered_curve_results import coverage
import queue_late as worker
from scorecard import FINAL, SIDES, TRANSFER, paired
import window_results


GROUPS = {**{name: (name,) for name in FINAL}, 'transfer': TRANSFER, 'medium+guarded': ('medium', 'guarded')}


def protocol():
    spec = window_results.protocol()
    require(plan.TARGET.name == 'cloud-late-e834' and plan.ROUNDS == spec.rounds == 40
            and plan.REFERENCE == spec.reference and plan.EXE == spec.exe
            and worker.CONTROLS == {'late-a': 'window-a', 'late-b': 'window-b'}
            and tuple(plan.SEEDS) == tuple(worker.CONTROLS), 'Changed late protocol')
    for job, old in worker.CONTROLS.items():
        require(plan.SEEDS[job] == spec.seeds[old] and worker.DEALS[job] == old+'-dev',
                'Changed late deal grid or seeds')
        for i, seed in enumerate(plan.SEEDS[job]):
            pin = early.CONTROLS[f'{old}-{i}']
            require(seed == pin['seed'] and plan.WORKLOADS[f'{job}-{i}'] == pin['workload']
                    and plan.PARENTS[job] == late_origins.PARENTS[pin['origin']]['checkpoint'],
                    'Changed delayed parent or schedule')
    return replace(spec, root=plan.TARGET.name, seeds=plan.SEEDS, manifest=plan.PLAN, launch=plan.LAUNCH)


def archived_panels():
    """Reopen only signed-off E449 data. Reuse its training proof and rescore every game."""
    attempt = early.ATTEMPT
    raw = late_origins.regular(attempt.parent/'window.verified.json').read_bytes()
    require(digest(raw) == early.REPORT, 'Changed E449 result')
    devices = json.loads(raw)['devices']
    spec = window_results.protocol()
    jobs, _ = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=spec)
    panels = {}
    for device, job in zip(devices, jobs, strict=True):
        name = job['name']
        cache = {}
        require(device['job'] == name and device['archive'] == receipts[name] == early.ARCHIVES[name],
                'Unverified E449 archive')
        for i in range(2):
            early.check_lane(device, f'{name}-{i}')
        files, hashes = heads.read_archive(attempt/(name+'.tar.gz'), job, receipts[name], cache_hashes=cache,
                                           extended=True, curve=True)
        queue = json.loads(files['queue.json'])
        require(queue['args'] == job['args'][1:] and queue['past'] == worker.PAST_SHA
                and {k: hashes[k] for k in base.PATHS.values()} == device['window']['measured'],
                'Changed E449 scored inputs')
        panels[name] = {label: base.checked_panel(files, cache, queue, label, job['args'][1]+'/'+path,
                                                 hashes[path], spec) for label, path in base.PATHS.items()}
        device['cache'] = cache
        del files
    return devices, panels


def paired_rows(before, after):
    """Report late minus early on identical controls, decks and opening indices."""
    rows = []
    for change in heads.compare(before, after, field=True):
        seat, group = change['seat'], change['opponent']
        rivals = GROUPS[group]
        keys = [('net', r) if seat == 'corp' else (r, 'net') for r in rivals]
        flips = [(a.winners[k] == seat, b.winners[k] == seat)
                 for a, b in zip(before[1], after[1], strict=True) for k in keys]
        wins = paired(before[1], seat, rivals)
        rows.append(dict(seat=seat, opponent=group, games=change['games'], early=change['before'],
                         late=change['after'], hard_control=wins['hard_wins'], **base.points(change),
                         gains=flips.count((False, True)), losses=flips.count((True, False))))
    return rows


def equivalence(files, original, active, cache):
    """Reconstruct every historical byte from the newly played complete outcomes.

    The E449 archive and the five current panels have already passed
    independent keyed validation. Never infer reuse from equal winners.
    """
    from controls import control_checksum
    import re

    def record(key, rows):
        checksum = control_checksum(key, rows)
        entry = dict(controls=[r['outcome'] for r in rows], checksum=checksum)
        raw = json.dumps(entry, separators=(',', ':'), allow_nan=False).encode()
        return checksum, digest(raw)

    require(len(cache) == len(FINAL) and set(original) == set(active) == set(FINAL)
            and all(re.fullmatch(r'dev/[0-9a-f]{64}\.json', key) for key in cache), 'Wrong E449 archive keys')
    mapping = {}
    for rival in FINAL:
        rows = [json.loads(line) for line in files[f'direct/{rival}.jsonl'].splitlines()]
        controls = [r for r in rows if 'net' not in (r['corp'], r['runner'])]
        key, = {r['control_key'] for r in rows}
        require(re.fullmatch('[0-9a-f]{64}', key) and f'dev/{key}.json' not in cache
                and len(controls) == heads.GAMES*(1 if rival == 'hard' else 2),
                'Expected a complete independently keyed baseline')
        reference, sha = record(key, controls)
        require(reference == active[rival] and all(r['control_reference'] == reference for r in rows),
                'Mismatched current control')
        matches = [k for k, h in cache.items() if record(Path(k).stem, controls) == (original[rival], h)]
        require(len(matches) == 1, 'Replayed '+rival+' controls differ from E449')
        mapping[rival] = dict(original=matches[0], current=f'dev/{key}.json', sha256=sha,
                              previous=original[rival], reference=reference, games=len(controls))
    require({r['original'] for r in mapping.values()} == set(cache)
            and len({r['current'] for r in mapping.values()}) == len(FINAL), 'Repeated control mapping')
    return mapping


def matched_controls(panels, original, proof):
    """Present a common reference only to paired comparisons after raw verification."""
    if not proof:
        return panels
    require(original == {k: v['previous'] for k, v in proof.items()} and
            all(settings['controls'] == {k: v['reference'] for k, v in proof.items()}
                for settings, _ in panels.values()), 'Different baseline after direct')
    return {k: (dict(settings, controls=original), games) for k, (settings, games) in panels.items()}


def comparison(files, panels, *, name, archived, original_cache=None):
    old = worker.CONTROLS[name]
    before = archived[old]
    require(before.keys() == panels.keys() == base.PATHS.keys(), 'Incomplete matched panels')
    extra = {}
    if original_cache is not None:
        original, active = before['direct'][0]['controls'], panels['direct'][0]['controls']
        if original != active:
            proof = equivalence(files, original, active, original_cache)
            panels = matched_controls(panels, original, proof)
            extra['rekeyed'] = proof
    direct = paired_rows(before['direct'], panels['direct'])
    lanes = {}
    for i, lane in enumerate(base.LANES):
        key = f'{old}-{i}'
        pin = early.CONTROLS[key]
        require(digest(files[lane+'-workload.json']) == pin['workload'], 'Mismatched E449 chance stream')
        contrasts = {}
        for n in (16, 40):
            label = f'{lane}-{n}'
            contrasts[str(n)] = paired_rows(before[label], panels[label])
        families = {seat: {group: family_effects(panels[lane+'-40'][1], before[lane+'-40'][1],
                                                      seat, GROUPS[group])
                           for group in ('hard', 'medium+guarded')} for seat in SIDES}
        lanes[lane] = dict(control=key, seed=pin['seed'], workload=pin['workload'], origin=pin['origin'],
                           early_checkpoint=pin['checkpoint'], early_adam_steps=pin['adam_steps'],
                           contrasts=contrasts, families=families)
    return dict(early_job=old, early_archive=early.ARCHIVES[old], deals=worker.DEALS[name],
                direct=direct, lanes=lanes, **extra)


def check_cache(new, old):
    """Only allow cold E834 direct controls with independently proven identity."""
    per_panel = heads.GAMES * (2*len(FINAL)-1)
    proof = new.get('detail', {}).get('rekeyed')
    if proof:
        require(set(proof) == set(FINAL)
                and {k: r['previous'] for k, r in proof.items()} == old['controls']
                and {k: r['reference'] for k, r in proof.items()} == new['controls']
                and {r['original'] for r in proof.values()} == set(old['cache'])
                and {r['current']: r['sha256'] for r in proof.values()} == new['cache']
                and all(r['games'] == heads.GAMES*(1 if k == 'hard' else 2) for k, r in proof.items())
                and new['hits'] == dict(dict.fromkeys(base.PATHS, per_panel), direct=0),
                'Inconsistent replayed E449 controls or cache hits')
        return dict(sha256=new['cache'], source_sha256=old['cache'], records=len(proof),
                    panels=len(base.PATHS), games_per_panel=per_panel, replayed=per_panel,
                    total_hits=sum(new['hits'].values()))
    require(len(old['cache']) == len(FINAL) and new['cache'] == old['cache']
            and new['controls'] == old['controls']
            and new['hits'] == dict.fromkeys(base.PATHS, per_panel), 'Incomplete or changed E449 controls')
    return dict(sha256=old['cache'], records=len(old['cache']), panels=len(base.PATHS),
                games_per_panel=per_panel, total_hits=sum(new['hits'].values()))


def summarize(devices, previous):
    def checkpoints(runs):
        return {sha for d in runs for group in ('measured', 'omitted_commitments')
                for sha in d['window'][group].values()}

    weights = checkpoints(devices)
    require(len(weights) == 162 and not weights.intersection(checkpoints(previous) | {worker.PAST_SHA})
            and all(len({r[k] for d in devices for r in d['openings'].values()}) == 4
                    for k in ('rollout', 'actions', 'behavior')), 'Repeated policy or training stream')
    ledger = {}
    for new, old in zip(devices, previous, strict=True):
        require(worker.CONTROLS[new['job']] == old['job'] and list(new['seeds']) == list(old['seeds'])
                and new['initial'] == plan.PARENTS[new['job']]
                and all(t['games'] == 17280 and t['epochs'] == 2 for t in new['training'].values()),
                'Changed starting weights or compact dose')
        ledger[new['job']] = check_cache(new, old)
    require(len({k for d in devices for k in d['cache']}) == 8, 'Repeated E449 cache key')
    pooled = None
    if not any(d['resumed'] for d in devices):
        seconds = sum(d['totals']['seconds'] for d in devices)
        count = sum(d['totals']['games'] for d in devices)
        decisions = sum(t['decisions'] for d in devices for t in d['training'].values())
        pooled = dict(games=count, gpu_seconds=seconds, games_per_gpu_hour=count*3600/seconds,
                      decisions=decisions, decisions_per_gpu_second=decisions/seconds)
    return dict(devices=devices, pooled=pooled, early_report=early.REPORT, control_ledger=ledger,
                games_per_seed={'16': 6912, '40': 17280},
                note='Detail compares E834 minus archived E449, with 32,768 extra full-model games before '
                     'equal compact training. Each pair of optimizer seeds shares one late origin and one '
                     '144-opening development grid. Intervals are paired within seed only. Device rows '
                     'measure learning within E834. Pooled timing excludes panels and historical games.')


def report(attempt, controller=None):
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    require(pins[plan.PAST] == worker.PAST_SHA and len(jobs) == 2, 'Wrong E834 jobs or frozen rival')
    previous, archived = archived_panels()
    devices = [base.device(attempt, job, receipts[job['name']], i, pins, plan, spec, scripts=worker.SCRIPTS,
                           coverage=coverage, window_check=window_results.terminal,
                           detail=partial(comparison, name=job['name'], archived=archived,
                                          original_cache=previous[i]['cache']))
               for i, job in enumerate(jobs)]
    return summarize(devices, previous)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--controller', type=Path)
    cli.add_argument('--recover', action='store_true',
                     help='Publish a missing verified report from both original terminal receipts')
    args = cli.parse_args()
    folder = args.attempt.resolve(strict=True)
    if args.recover:
        from peer_follow import save
        require(args.controller is None and folder.parent == plan.TARGET.resolve(strict=True)
                and folder.name.startswith('attempt-'), 'Expected the original E834 attempt and ledger')
        # Seeds in the experiment plan are tuples. Compare the exact JSON
        # representation that the publisher stores (arrays for both lanes).
        result = json.loads(json.dumps(report(folder), allow_nan=False))
        output = folder/'late.verified.json'
        if not output.exists():
            save(output, result, exclusive=True)
        require(json.loads(late_origins.regular(output).read_bytes()) == result, 'Different terminal report')
        print(json.dumps(dict(clock=result['pooled'], hits={k: v['total_hits']
                              for k, v in result['control_ledger'].items()}), allow_nan=False))
    else:
        print(json.dumps(report(folder, args.controller), allow_nan=False))
