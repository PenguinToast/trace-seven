"""Local receipt verification for matched Scratch architecture studies.

From game/ run (or substitute cloud-relations-e143b):
  python -B bench/neural/structure_replicates.py .neural/cloud-depth-e125 --preflight
  python -B bench/neural/structure_replicates.py .neural/cloud-depth-e125/attempt-... --controller LOG [--partial] [--load] [--json [--sensitivity]]

Preflight checks the frozen input bytes, experiment recipes and public rollout
assignments only. A partial report requires terminal receipts in lane order and
omits comparisons until the corresponding paired worker has finished. Paired
intervals cluster the 144 development openings within one seed. Throughput
uses each training launch up to the following launch, excluding panels.
"""
import argparse
from dataclasses import dataclass, replace
import json
from pathlib import Path, PurePosixPath
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from context_replicates import (BLOCK, END, START, plan, snapshot, terminal_receipts, training,
                                verified_panels, verify_inputs)
from critic_replicates import spread
from curve import difference
from dual_report import require
from fork_curve import checkpoint_config, read
from latent_replicates import CHECKS, GROUPS, display, results, training_load
from scale import assignments, schedule
from scorecard import SIDES, paired


@dataclass(frozen=True)
class Study:
    key: str
    seeds: dict
    variants: dict
    parameters: int
    manifest: str
    launch: str
    reference: str
    source: str
    blocks: int = 2

    @property
    def panels(self):
        return tuple(range(START, START + self.blocks * BLOCK + 1, END - START))

    @property
    def snapshot_limits(self):
        if self.blocks == 2:
            return {}
        return dict(max_checkpoints=self.blocks, max_mib=48*self.blocks, metrics_mib=96)

    @property
    def jobs(self):
        if len(self.variants) == 1:
            arm, = self.variants
            return ('scratch-base', f'scratch-{arm}', f'pair-base-{arm}')
        a, b = self.variants
        return ('scratch-base', f'scratch-{a}', f'pair-base-{a}', f'scratch-{b}',
                f'pair-base-{b}', f'pair-{a}-{b}')

    def treatment(self, seed, arm, parent):
        if arm == 'base':
            return {}
        return {self.key: dict(at=START, parent=parent, seed=self.seeds[seed], **self.variants[arm])}


# Hash jobs, lanes and file digests together. The last two pins in each study
# are the Linux-ordered train.reference_hash and scale.sources respectively.
STUDIES = {
    'cloud-depth-e125': Study(
        'depth_fork', {'depth-a': 109, 'depth-b': 113},
        dict(extra=dict(layout='two-read', depth=5), read=dict(layout='alternating', depth=5)), 3500035,
        '7c564b0964f06c75f774da063a3d0de3a249efcc8f5c686774890ce5ff1c0dbc',
        '3abb05c01517c144dc8483c6e5ba5db07dff68fd8003f25a63e16246d4bffbff',
        'f00ea0a0d4e0c50fdbea7aca97269ff4b8e347fa90a267912148b61cdd5d15e6',
        '9cc402b4db5ff9c3bf927d01f9af2fbe20634bba95be10944bc0e365c60ff8c3'),
    'cloud-relations-e143b': Study(
        'relation_fork', {'relations-a': 151, 'relations-b': 157},
        dict(server=dict(mode='server'), breaker=dict(mode='breaker')), 2634883,
        'e4442d71854a04dbfc375bc3449d61edfbc8b7478a77aff74dbd674a8813ef9a',
        'ee1f8af368556d51262a3c022e344057e08af2ebbfdf1fc1c8c2cf647fe65d82',
        '1cafec5f943f433d6c4a35e613bca7f97868f9083e94f3ef54825b90a2fc1b67',
        '429b4961c0a48eda84f9fd269f93f30f053e5cac089b70afb36af5017fcb77a5'),
    'cloud-recent-e168b': Study(
        'relation_fork', {'recent-a': 197, 'recent-b': 199},
        dict(recent=dict(mode='recent')), 2624899,
        '6c9aab34aff2c73eea36d7985d92ef14e62472a0d9e6b5a9c4eb2576b35edff4',
        'cf58bfd71327cb6436ca65785024f86c20c0bac0d63e469fba2baaac731d16a1',
        '07401b2c9ad5ce615dc0fa2f8c9b0ddbdb2acc10d36e24dbb7b1f5fd615686a0',
        'b5bda820ec4a9d06bf55c2f11a78f84a8255623e7cb48c2dcff603bc888cdca2'),
    'cloud-recent-e222': Study(
        'relation_fork', {'recent-c': 313, 'recent-d': 317},
        dict(recent=dict(mode='recent')), 2624899,
        '4cf53667c5fa85daa950cf33eaf7b5a7ebff4ecffa63a27a6b936632573ad88e',
        '81da9a9d29e8f91aaedbbba14ad4a553eeafefb741ea8544ec984fc218a3a3c1',
        '07401b2c9ad5ce615dc0fa2f8c9b0ddbdb2acc10d36e24dbb7b1f5fd615686a0',
        'b5bda820ec4a9d06bf55c2f11a78f84a8255623e7cb48c2dcff603bc888cdca2'),
    'cloud-decks-e162': Study(
        'relation_fork', {'decks-a': 181, 'decks-b': 191},
        dict(designs=dict(mode='designs'), copies=dict(mode='copies')), 2628739,
        '6f425d13584074915fc7602aacf26c3683cfec5bb8cc9cdb3d9f56054d92ffab',
        '76e6e2294b4091406f36ff6a1178e42b0b40c9e4d0f15fcf73b2f75f25a05f74',
        'e57e37dea65e8e21150116e1a36972466ac1d54dee846bd5b86c472366758dd6',
        'c1f54457969b8682e1125307a529ce34cadcf4827c1cfbee041e84803cffc535'),
}
LONG_RECENT = 'cloud-recent-e253'
STUDIES[LONG_RECENT] = replace(
    STUDIES['cloud-recent-e222'], seeds={'recent-e': 367, 'recent-f': 373}, blocks=8,
    manifest='0862173303fe33d12487283555bc7014737e115fc47962023a25baec258916d9',
    launch='3d2dc5bff428bd43e583e29255790dc9b8a82493429d807329f21b5da911bcbf')
TURN_MEMORY = 'cloud-turn-e298'
STUDIES[TURN_MEMORY] = replace(
    STUDIES[LONG_RECENT], seeds={'recent-g': 607, 'recent-h': 617},
    variants=dict(recent=dict(mode='recent'), turn=dict(mode='turn_memory')),
    reference='310e8f45b051d5754811f215f4a51dd970f86a04270114c65d10aca4d3d76944',
    source='a9c0ad5c162fe8acb2eb9b3433e90a04f36e77eb1961bf06c7f066ea31e2ae39',
    manifest='3857ef88bc0605fe54afd69babbcefbe6250223d5243cbcd14c280e9f59d215f',
    launch='4bf3b3f7b7512a7b8c06f75213be83c4e6106653d2904fb3a4ab2d70d4b9c82c')
PARENT = '.neural/long-f/scratch-245760.pt'
RIVAL = '.neural/long-d/imitation-049152.pt'


def recipe(study, pins, seed, arm):
    """Expected experiment.json apart from the temporary Bun executable path."""
    anchor = dict(games=START, parent=pins['.neural/long-f/experiment.json'], dispatch={},
                  source='9f8ee004b2fd377d7fdd41e08a19482de1cbf1b7b1252004a16e704aa6ae690e')
    for kind, n in [('models', START), ('past', START - BLOCK)]:
        prefix = f'.neural/long-f/scratch-{n}'
        anchor[kind] = dict(scratch=pins[prefix + '.pt'])
        anchor['dispatch'][kind] = dict(scratch=pins[prefix + '.dispatch.jsonl'])
    fork = study.treatment(seed, arm, pins[PARENT])
    fixed = dict(source=study.source, imitation=pins['.neural/study/imit-v2.pt'], rival=pins[RIVAL],
                 config=dict(width=192, depth=3, mechanics=True), lane='scratch', anchor=anchor,
                 games=1024, workers=16, parallel=1024, evaluation=144, groups=1, batch=1024, temperature=.6,
                 runtime=dict(sha256=pins['bun'], version='1.4.4'), training=seed, training_seed=study.seeds[seed],
                 binary=True, bf16=True, bucket=True, cuda_graphs=True, headless=True, persistent=True,
                 progress=0., fade=8192, ordinary_beliefs=True, deterministic=True, resident=True,
                 registration_prefix=True, **fork)
    verify_inputs(fixed, pins)
    if study.blocks != 2:
        fixed['eval_every'] = END - START
    steps = [s for s in schedule(study.panels[-1], BLOCK, lane='scratch', at=START,
                                 eval_every=fixed.get('eval_every', 16384), **fork) if s['start'] >= START]
    require(len(steps) == study.blocks and all(s['past'] == s['start'] - BLOCK for s in steps)
            and tuple(s['end'] for s in steps if s['evaluate']) == study.panels[1:],
            'Unexpected training or panel schedule')
    for step in steps:
        checkpoint_config(fixed, step)
    return dict(fixed=fixed, steps=steps)


def preflight(root):
    study = STUDIES[root.name]
    pins = plan(root, pin=study.manifest)
    lanes, configurations = {}, {}
    for seed in study.seeds:
        for arm in ('base', *study.variants):
            p = recipe(study, pins, seed, arm)
            hashes = [h for step in p['steps'] for h in assignments(p['fixed'], step)]
            require(len(set(hashes)) == 2*study.blocks and lanes.setdefault(seed, hashes) == hashes,
                    'Mismatched training assignments')
            configurations[arm] = checkpoint_config(p['fixed'], p['steps'][0])
    require(len({h for lane in lanes.values() for h in lane}) == 4*study.blocks, 'Repeated assignment across seeds')
    return dict(queue=root.name, launch=study.launch, source=study.source, reference=study.reference,
                parent=pins[PARENT], rival=pins[RIVAL], configurations=configurations, assignments=lanes)


def receipts(controller, attempt, partial):
    queue = attempt.parent.name
    study = STUDIES[queue]
    slots = {f'{seed}-{job}': i for i, seed in enumerate(study.seeds) for job in study.jobs}
    hashes = terminal_receipts(controller, attempt, queue, study.launch, slots, training_marks=(0, study.blocks))
    require(hashes, 'No completed jobs for this attempt')
    for seed in study.seeds:
        lane = [f'{seed}-{job}' for job in study.jobs]
        completed = [name for name in lane if name in hashes]
        require(completed == lane[:len(completed)], 'Missing earlier completion for ' + seed)
    pending = [name for name in slots if name not in hashes]
    require(partial or not pending, 'Missing terminal receipts: ' + ', '.join(pending))
    return hashes, pending


def protocol(study, pins, seed, arm, experiment):
    expected = recipe(study, pins, seed, arm)
    executable = experiment['fixed']['runtime']['executable']
    expected['fixed']['runtime']['executable'] = executable
    require(PurePosixPath(executable).name == 'bun'
            and json.dumps(experiment, sort_keys=True) == json.dumps(expected, sort_keys=True),
            'Wrong source, training settings, weights, schedule or treatment')
    return study.treatment(seed, arm, pins[PARENT])


def check_log(records, step, parameters, fork):
    header, meta = records[:2]
    expected = dict(teacher_free=True, games=step['start'], used_past_style=False, used_past_ice_style=False,
                    belief_mode='shared', progress_schedule=dict(initial=0., fade=253952, start=START),
                    used_progress=False, used_handicap=False, **fork)
    require(header['parameters'] == parameters and header['prints'] == 613 and meta == expected
            and (step['start'] != START or header['prior_choices'] == 69275274),
            'Wrong parameter count, starting choice counter or learner metadata')


def through_panel(study, arm, root, experiment, checkpoints, log, *, blocks, available):
    """Restrict a verified snapshot to the launches and weights through one development panel."""
    steps = experiment['steps']
    require(0 < blocks <= available <= len(steps) and steps[blocks-1]['end'] in study.panels[1:],
            'Expected a committed panel boundary')
    paths = [str(root.name / f"scratch-{s['end']}.pt") for s in steps[:available]]
    require(set(paths) == set(checkpoints), 'Unexpected snapshot checkpoint population')
    points = tuple(n for n in study.panels if n <= steps[blocks-1]['end'])
    count = blocks + len(points) - 1 + int(arm == 'base')
    commands = [json.loads(s) for s in log.splitlines() if s.startswith('{')]
    launches = [r for r in commands if 'command' in r]
    require(len(launches) >= count, 'Missing committed panel launch')
    active = '\n'.join(json.dumps(r) for r in launches[:count])
    return (dict(experiment, steps=steps[:blocks]), {k: checkpoints[k] for k in paths[:blocks]}, active, points)


def arm_data(attempt, pins, hashes, seed, arm, *, prefix=None):
    study = STUDIES[attempt.parent.name]
    name = f'{seed}-scratch-{arm}'
    root, checkpoints, log = snapshot(attempt, name, hashes[name], **study.snapshot_limits)
    experiment = read(root / 'experiment.json')
    fork = protocol(study, pins, seed, arm, experiment)
    points = study.panels
    if prefix is not None:
        experiment, checkpoints, log, points = through_panel(
            study, arm, root, experiment, checkpoints, log, **prefix)
    flags = ('--' + study.key.replace('_', '-'), json.dumps(fork[study.key], sort_keys=True)) if fork else ()
    t = training(root, checkpoints, log, experiment, arm, baseline='base', extra=flags,
                 source=seed.split('-')[0] + '-source', points=points)
    for step in experiment['steps']:
        file = read(root / f"scratch-{step['end']}.json")['log']
        lines = (root / file).read_text('utf8').splitlines()
        check_log([json.loads(s) for s in lines if s.startswith('{')], step, study.parameters if fork else 2610307, fork)
    info = read(root / f'scratch-{START}-dev.json')
    initial = PurePosixPath(info.get('initial_from', ''))
    require(initial.parts[-2:] == (('.neural', seed + '-scratch-base') if fork else ()),
            'Unexpected initial panel source')
    return t, verified_panels(root, experiment['fixed'], checkpoints, study.reference, points=points)


def family_counts(baseline, candidate):
    """Report paired switches by the learner's own family, separately in each seat."""
    result = {}
    for old, new in zip(baseline, candidate, strict=True):
        require((old.identities, old.labels, old.lists) == (new.identities, new.labels, new.lists),
                'Mismatched openings in family report')
        for j, seat in enumerate(SIDES):
            family = result.setdefault(seat, {}).setdefault(old.families[j], {})
            for group in ('hard', 'transfer'):
                counts = family.setdefault(group, dict(games=0, baseline=0, fork=0, gained=0, lost=0, hard_control=0))
                for opp in GROUPS[group]:
                    actor, control = (('net', opp), ('hard', opp)) if not j else ((opp, 'net'), (opp, 'hard'))
                    require(old.winners[control] == new.winners[control], 'Mismatched family control')
                    a, b = old.winners[actor] == seat, new.winners[actor] == seat
                    counts['games'] += 1
                    counts['baseline'] += a
                    counts['fork'] += b
                    counts['gained'] += b and not a
                    counts['lost'] += a and not b
                    counts['hard_control'] += old.winners[control] == seat
    return result


def comparison(saved, study, parent, seed, left, right, first, populations, *, intermediate=None):
    """Reproduce the pinned fork_curve report without deserializing either model."""
    before, after = [study.treatment(seed, arm, parent).get(study.key) for arm in (left, right)]
    worker, rows, curve = [], [], []
    groups = GROUPS if study.blocks == 2 else dict(GROUPS, medium_guarded=('medium', 'guarded'))
    for end in study.panels[1:]:
        games = populations if end == study.panels[-1] else intermediate[end]
        for seat in SIDES:
            for group, rivals in groups.items():
                a = paired(populations['initial'], seat, rivals)
                b, c = (paired(games[k], seat, rivals) for k in (left, right))
                d = difference(games[right], games[left], seat, rivals)
                row = dict(seat=seat, group=group, games=b['games'], baseline=b['wins'], fork=c['wins'])
                if group in GROUPS:
                    worker.append(dict(end=end, **row, initial=a['wins'], baseline_rate=b['rate'],
                                       fork_rate=c['rate'], **d))
                row.update(pp=d['delta'] * 100, paired95_pp=[100*v for v in d['paired95']] if d['paired95'] else None)
                if end == study.panels[-1] and group in GROUPS:
                    rows.append(row)
                if study.blocks > 2:
                    curve.append(dict(end=end, initial=a['wins'], hard_control=a['hard_wins'], **row))
    evidence = dict(treatment=study.key, before=before, after=after, initial_rollouts=[first, first],
                    same_initial_rollout=True, rows=worker)
    require(saved == dict(start=START, deals=144, lanes=dict(scratch=evidence)),
            'Paired worker report differs from the verified games or architecture')
    result = dict(baseline=left, fork=right, rows=rows, by_family=family_counts(populations[left], populations[right]))
    if curve:
        result['curve'] = curve
    return result


def sensitivity(populations, timing, left, right):
    """Explore dependence on one rival, one deck family or training cost.

    Only call after verifying a terminal comparison, including its common
    starting panel. Omit one rival from the transfer set at a time.
    """
    from width_measure import efficiency

    a = dict(initial=populations['initial'], final=populations[left])
    b = dict(initial=populations['initial'], final=populations[right])
    field = GROUPS['transfer']
    groups = {'hard': GROUPS['hard'], 'transfer': field}
    for omitted in field:
        groups['without_' + omitted] = tuple(r for r in field if r != omitted)
    for seat in SIDES:
        for label, rivals in groups.items():
            d = difference(b['final'], a['final'], seat, rivals)
            costs = efficiency(a, b, seat, rivals, timing[left]['wall_s'], timing[right]['wall_s'])
            yield dict(seat=seat, group=label, games=len(rivals) * len(a['initial']),
                       pp=d['delta'] * 100, paired95_pp=[100*v for v in d['paired95']] if d['paired95'] else None,
                       **costs)


def trial(attempt, pins, hashes, seed, *, diagnostics=False):
    study = STUDIES[attempt.parent.name]
    timing, populations, arms, pairs = {}, {}, {}, {}
    intermediate = {n: {} for n in study.panels[1:-1]}
    for job in study.jobs:
        name = f'{seed}-{job}'
        if name not in hashes:
            break
        if job.startswith('pair-'):
            _, left, right = job.split('-')
            _, _, log = snapshot(attempt, name, hashes[name])
            pairs[job] = comparison(json.loads(log), study, pins[PARENT], seed, left, right,
                                    timing['base']['rollout_hashes'][0], populations, intermediate=intermediate)
            if diagnostics:
                pairs[job]['sensitivity'] = list(sensitivity(populations, timing, left, right))
            continue
        arm = job.removeprefix('scratch-')
        t, (start, *middle, end) = arm_data(attempt, pins, hashes, seed, arm)
        for budget, panel in zip(intermediate, middle, strict=True):
            intermediate[budget][arm] = panel[2]
        if arm == 'base':
            baseline = start
            populations['initial'] = start[2]
        else:
            require(start[:2] == baseline[:2] and t['assignments'] == timing['base']['assignments']
                    and t['rollout_hashes'][0] == timing['base']['rollout_hashes'][0],
                    'Changed initial rollout, training assignments, controls or starting panel')
        timing[arm], populations[arm] = t, end[2]
        arms[arm] = results(start[2], end[2], t['wall_s'])
    caps = {key: sum(len(d.capped) for d in games) for key, games in populations.items()}
    for budget, values in intermediate.items():
        caps.update({f'{k}-{budget}': sum(len(d.capped) for d in games) for k, games in values.items()})
    return dict(seed=seed, training_seed=study.seeds[seed], training=timing, arms=arms, pairs=pairs, caps=caps)


def report(attempt, controller, *, partial=False, diagnostics=False):
    study = STUDIES[attempt.parent.name]
    pins = plan(attempt.parent, pin=study.manifest)
    hashes, pending = receipts(controller, attempt, partial)
    trials = [trial(attempt, pins, hashes, seed, diagnostics=diagnostics)
              for seed in study.seeds if seed + '-scratch-base' in hashes]
    if len(trials) == 2:
        a, b = [t['training']['base'] for t in trials]
        require(a['rollout_hashes'][0] != b['rollout_hashes'][0]
                and set(a['assignments']).isdisjoint(b['assignments']), 'Reused seed or training assignments')
    data = dict(queue=attempt.parent.name, attempt=attempt.name, launch=study.launch, checks=CHECKS,
                parent=pins[PARENT], rival=pins[RIVAL], archives=hashes, pending=pending, complete=not pending,
                trials=trials)
    if not pending:
        data['contrasts'] = {
            key: [dict(seat=x['seat'], group=x['group'], pp=spread([x['pp'], y['pp']]))
                  for x, y in zip(*(t['pairs'][key]['rows'] for t in trials), strict=True)]
            for key in trials[0]['pairs']}
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('path', type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--controller', type=Path)
    mode.add_argument('--preflight', action='store_true')
    parser.add_argument('--partial', action='store_true')
    parser.add_argument('--json', action='store_true')
    parser.add_argument('--load', action='store_true', help='Intersect both training clocks with local GPU samples')
    parser.add_argument('--sensitivity', action='store_true',
                        help='Include per-hour and leave-one-out diagnostics for verified JSON pairs')
    args = parser.parse_args()
    if args.sensitivity and (args.preflight or not args.json):
        parser.error('Sensitivity requires --controller and --json')
    if args.load and (args.preflight or args.partial):
        parser.error('Load summaries require complete results')
    if args.preflight:
        if args.partial:
            parser.error('Partial reports need a controller log')
        print(json.dumps(preflight(args.path), allow_nan=False))
        return
    data = report(args.path, args.controller, partial=args.partial, diagnostics=args.sensitivity)
    if args.load:
        data['load'] = training_load(args.path, data)
    display(data, args.json)


if __name__ == '__main__':
    main()
