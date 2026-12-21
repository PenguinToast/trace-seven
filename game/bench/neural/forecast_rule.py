"""E907. Matched E899 forecasts on two independent Scratch lineages.

Keep the two PPO epochs and the same verified games at the first update.
The clock, labels and head are identical in each pair. Only the shared arm
propagates its auxiliary loss through the chosen action's representation.
"""
from copy import copy
import json
from math import isclose, isfinite
from pathlib import Path
import re

import forecast_parents as source
from forecast_parents import digest, require
from forecast_registration import ROUNDS, SEEDS, WORKLOADS


BASE, ENTROPY = 3e-6, .003
MID = 16
PROFILE = 'manual-compact-9-pass'
LANES = ('lane0', 'lane1')
TREATMENT = {'forecast-a': 1, 'forecast-b': 0}


def _job(seed):
    hits = [name for name, seeds in SEEDS.items() if seeds == (seed, seed)]
    require(type(seed) is int and len(hits) == 1, 'Unknown forecast seed')
    return hits[0]


def forecast_mode(record):
    mode = record.get('forecast')
    require(mode in ('probe', 'shared') and record['shared'] is True,
            'Expected a streamed forecast arm')
    return mode


def check_workloads(name, lane, raw, sibling, small):
    """Smoke uses two games per update. Both lanes still need identical bytes."""
    require(name in SEEDS and lane in LANES and type(small) is bool and raw and raw == sibling,
            'Unmatched forecast workloads')
    if not small:
        pin = digest(raw)
        require(pin == WORKLOADS[name+'-0'] == WORKLOADS[name+'-1'], 'Changed forecast workload')


class Course:
    def __init__(self, manifest, pin):
        self.parents = source.decode(manifest, pin)
        require(ROUNDS == 40 and set(self.parents) == set(SEEDS) == set(TREATMENT)
                and set(WORKLOADS) == {f'{job}-{slot}' for job in SEEDS for slot in (0, 1)}
                and len(set(WORKLOADS.values())) == 2, 'Wrong forecast origins or workload count')
        self.previous = {p['workload'] for p in self.parents.values()}
        previous_seeds = {p['seed'] for p in self.parents.values()}
        require(len(self.previous) == 2 and self.previous.isdisjoint(WORKLOADS.values())
                and len({p['checkpoint'] for p in self.parents.values()}) == 2,
                'Repeated forecast start or workload')
        for job, seeds in SEEDS.items():
            require(_job(seeds[0]) == job and seeds[0] not in previous_seeds
                    and self.parents[job]['rate'] == BASE and WORKLOADS[job+'-0'] == WORKLOADS[job+'-1'],
                    'Changed forecast pairing or inherited rate')

    def assignment(self, seed, lane, workload):
        job = _job(seed)
        require(lane in LANES and isinstance(workload, str) and re.fullmatch('[0-9a-f]{64}', workload)
                and workload not in self.previous, 'Invalid forecast lane or reused parent workload')
        return dict(parent=self.parents[job].copy(), seed=seed, workload=workload,
                    rate=BASE, entropy=ENTROPY, shared=True,
                    forecast='shared' if LANES.index(lane) == TREATMENT[job] else 'probe')

    def stage(self, seed, origin, dest, base, profile, teacher_free):
        job = _job(seed)
        require(teacher_free is True and profile == PROFILE and base['version'] == 2
                and origin.resolve(strict=True) == origin.absolute() and origin.is_file()
                and dest.name == 'scratch.partial' and dest.parent.name == job and not dest.is_symlink(),
                'Invalid forecast handoff')
        payload = origin.read_bytes()
        source.admit(self.parents[job], job, payload)
        dest.write_bytes(payload)

    def admit(self, args, spec, raw, rounds):
        root, lane = args.output.parent, args.output.name
        record = self.assignment(args.seed, lane, digest(raw))
        small = args.device == 'cpu'
        require(root.name == _job(args.seed) and args.checkpoint == root/'scratch.pt'
                and args.checkpoint.resolve(strict=True) == args.checkpoint.absolute()
                and args.workload == root/(lane+'-workload.json') and len(rounds) == args.iterations
                and all(r['seed'] == f'{root.name}-0/{i}/0' and r['games'] == (2 if small else 432)
                        for i, r in enumerate(rounds))
                and not args.transfer and spec['profile'] == PROFILE and args.device in ('cpu', 'cuda')
                and args.lr == BASE and args.epochs == 2 and args.length == 16 and args.batch == 1024
                and args.kl_penalty == .2 and args.entropy == ENTROPY
                and all(getattr(args, k, False) is True for k in (
                    'forced_passes', 'current_links', 'ppo_no_prefill', 'stream_audit', 'persistent_audit',
                    'overlap_credit', 'catalogue_padding', 'packed_rollout', 'defer_hashes', 'repair_mismatches'))
                and not any(hasattr(args, k) for k in ('conversion_rounds', 'runner_critic', 'block_sample',
                                                      'resume', 'resumable', 'queued_ppo'))
                and (args.iterations, args.parallel, args.audit_workers)
                    == ((4, 2, 2) if small else (ROUNDS, 384, 12)), 'Changed forecast training settings')
        sibling = LANES[1-LANES.index(lane)]
        check_workloads(root.name, lane, raw, (root/(sibling+'-workload.json')).read_bytes(), small)
        source.admit(record['parent'], root.name, args.checkpoint.read_bytes())
        return record

    def ppo_args(self, args, record):
        require(record == self.assignment(args.seed, args.output.name, record['workload'])
                and args.output.parent.name == _job(args.seed)
                and args.lr == BASE and args.epochs == 2 and args.entropy == ENTROPY, 'Wrong forecast arm')
        return copy(args)

    def check_conversion(self, folder, saved, meta, count, switch):
        record = self.assignment(saved['seed'], folder.name, saved['workload_sha256'])
        require(switch is None and saved['iterations'] == count and count in (4, ROUNDS)
                and folder.parent.name == _job(saved['seed'])
                and saved['checkpoint_sha256'] == record['parent']['checkpoint']
                and saved['lr'] == BASE and saved['entropy'] == ENTROPY and saved['epochs'] == 2
                and meta.get('warm_rate') == record and meta['source'] == saved['checkpoint']
                and Path(saved['checkpoint']) == folder.parent/'scratch.pt'
                and all('conversion_rounds' not in s and s.get('ppo_no_prefill') is True
                        for s in (saved, meta)), 'Wrong forecast endpoint')
        rows = map(json.loads, folder.with_suffix('.log').read_bytes().splitlines())
        timers = [r for r in rows if 'total_s' in r]
        require(len(timers) == count and all(t.get('warm_rate') == record and t.get('ppo_no_prefill') is True
                and t.get('effective_lr') == BASE and t.get('effective_entropy') == ENTROPY for t in timers),
                'Wrong forecast prefix')
        head = meta['forecast']
        require(head['mode'] == forecast_mode(record) and head['next'] == count
                and head['width'] == 192 and head['weight'] == .02 and head['rate'] == .0003
                and head['steps'] == sum(p['steps'] for t in timers for p in t['shared']['passes']),
                'Changed forecast checkpoint')
        if folder.name == 'lane1':
            first = json.loads((folder.parent/'lane0'/'0000.ready.json').read_bytes())
            require(first['log'][-1]['future_labels'] == timers[0]['future_labels'],
                    'Unmatched first forecast labels')


def verify(log):
    """Verify one marker. The queue binds its assignment and cumulative AdamW age."""
    from stream_epoch import verify as coverage
    report = coverage(log)
    update, timer = log[-4], log[-1]
    mode = forecast_mode(timer['warm_rate'])
    labels = timer.get('future_labels')
    cpu = timer['shared']['device'] == 'cpu'
    games, lessons = (2, 0) if cpu else (432, 2)
    require(type(labels) is dict and labels.keys() == {
                'games', 'lessons', 'rows', 'weights', 'menus_sha256', 'corp', 'runner'}
            and labels['games'] == update['games'] == games and labels['lessons'] == lessons
            and labels['rows'] == report['observations'] and labels['weights'] == [125, 100, 80, 64]
            and isinstance(labels['menus_sha256'], str) and re.fullmatch('[0-9a-f]{64}', labels['menus_sha256'])
            and type(update['iteration']) is int and 0 <= update['iteration'] < (4 if cpu else ROUNDS)
            and update['teacher_free'] is True, 'Wrong forecast coverage')
    voluntary = eligible = 0
    for side in ('corp', 'runner'):
        row = labels[side]
        require(type(row) is dict and row.keys() == {'voluntary', 'eligible'}
                and type(row['voluntary']) is type(row['eligible']) is int and row['voluntary'] >= 0
                and max(0, row['voluntary']-4*(games-lessons)) <= row['eligible'] <= max(0, row['voluntary']-4),
                'Invalid forecast horizon')
        voluntary += row['voluntary']
        eligible += row['eligible']
    require(voluntary <= update['decisions'] and (lessons or voluntary == update['decisions']),
            'Unexpected forecast decisions')
    previous = baseline = None
    for epoch, counts in zip(log[-3:-1], report['passes'], strict=True):
        stats = epoch['ppo'].get('forecast')
        require(type(stats) is dict and stats.keys() == {'mode', 'eligible', 'squared_error', 'zero_error', 'steps'}
                and stats['mode'] == mode and type(stats['eligible']) is int and stats['eligible'] == eligible
                and all(type(stats[k]) is float and isfinite(stats[k]) and stats[k] >= 0
                        for k in ('squared_error', 'zero_error'))
                and stats['zero_error'] <= 127*eligible and type(stats['steps']) is int,
                'Invalid forecast measurements')
        if previous is None:
            previous = stats['steps']-counts['backward']
            baseline = stats['zero_error']
            require(previous >= 2*update['iteration'] and (previous == 0) == (update['iteration'] == 0),
                    'Wrong initial forecast optimizer age')
        require(stats['steps'] == previous+counts['backward']
                and isclose(stats['zero_error'], baseline, rel_tol=1e-5),
                'Unmatched forecast labels or optimizer steps')
        previous = stats['steps']
    return report


def binding(manifest):
    """Embed the authenticated assignment into the new worker's warm_rate.py."""
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from forecast_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT, forecast_mode, verify
from forecast_parents import restore

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
