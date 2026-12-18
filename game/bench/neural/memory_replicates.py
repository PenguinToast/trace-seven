"""Read local E128 Memory terminal archives without loading checkpoints.

From game/ run
  python -B bench/neural/memory_replicates.py .neural/cloud-memory-e128 --preflight
  python -B bench/neural/memory_replicates.py .neural/cloud-memory-e128/attempt-... --controller .neural/cloud-credit-e129/after14.log [--partial] [--load] [--json]

Connected minus Detached isolates gradient flow across step 16. Comparisons
to Base also change the sequence length and minibatches. Intervals cluster
by opening within each training seed. A partial report requires each paired
worker's own receipt before showing its contrast.
"""
import argparse
import json
import math
from pathlib import Path, PurePosixPath
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from context_replicates import START, END, BLOCK, check_launch, plan, snapshot, terminal_receipts, verified_panels
from critic_replicates import spread
from critic_throughput import _block
from dual_report import require
from fork_curve import read, rollouts
from latent_replicates import CHECKS, display, results, training_load
from scale import assignments, stats
from structure_replicates import PARENT, RIVAL, Study, check_log, comparison, protocol, recipe


class Memory(Study):
    def treatment(self, seed, arm, parent):
        require(arm == 'base' or arm in self.variants, 'Unknown Memory arm')
        return {} if arm == 'base' else {self.key: arm}


QUEUE = 'cloud-memory-e128'
# Jobs/lanes/files, controller plan, then frozen Linux reference_hash and sources.
STUDY = Memory('memory_credit', {'memory-a': 127, 'memory-b': 131}, dict(detached=32, connected=32), 2610307,
               '9bd99b575e541f03be3c1bd5dfad4edb6c0de83d88d3531ffcec16500a87a89b',
               '70ed0b3d8b5fb755612a39aeff82d46d167c2c0a62bd539042bb2ec871bbf482',
               '9e3956b2dc5bafc86f778dc86fa51ece5bca6456ead10640e7b75d2f60a681f6',
               '03c7b25ddaa34b3d041cb3e44da218b9ea10ba57fffdea2b93c090eb752e762f')


def preflight(root):
    require(root.name == QUEUE, 'Expected the E128 Memory queue')
    pins = plan(root, pin=STUDY.manifest)
    lanes = {}
    for seed in STUDY.seeds:
        for arm in ('base', *STUDY.variants):
            p = recipe(STUDY, pins, seed, arm)
            deals = [h for step in p['steps'] for h in assignments(p['fixed'], step)]
            require(len(deals) == 4 and lanes.setdefault(seed, deals) == deals, 'Changed training assignments')
    require(len({h for lane in lanes.values() for h in lane}) == 8, 'Repeated training assignments')
    return dict(queue=QUEUE, launch=STUDY.launch, source=STUDY.source, reference=STUDY.reference,
                parent=pins[PARENT], rival=pins[RIVAL], assignments=lanes, seeds=STUDY.seeds)


def receipts(controller, attempt, partial):
    require(attempt.parent.name == QUEUE, 'Expected the E128 Memory queue')
    slots = {f'{seed}-{job}': i for i, seed in enumerate(STUDY.seeds) for job in STUDY.jobs}
    hashes = terminal_receipts(controller, attempt, QUEUE, STUDY.launch, slots)
    require(hashes, 'No completed Memory jobs for this attempt')
    for slot in range(2):
        lane = [k for k in slots if slots[k] == slot]
        done = [k for k in hashes if slots[k] == slot]
        require(done == lane[:len(done)], 'Missing or out-of-order Memory completion')
    pending = [k for k in slots if k not in hashes]
    require(partial or not pending, 'Missing terminal receipts: ' + ', '.join(pending))
    return hashes, pending


def arm_data(attempt, pins, hashes, seed, arm):
    name = f'{seed}-scratch-{arm}'
    root, checkpoints, log = snapshot(attempt, name, hashes[name])
    experiment = read(root / 'experiment.json')
    fork = protocol(STUDY, pins, seed, arm, experiment)
    fixed, mode = experiment['fixed'], fork.get(STUDY.key)
    extra = ('--memory-credit', mode, '--length', str(STUDY.variants[mode])) if mode else ()
    info = read(root / f'scratch-{START}-dev.json')
    initial = PurePosixPath(info.get('initial_from', ''))
    require(initial.parts[-2:] == (('.neural', seed + '-scratch-base') if mode else ()),
            'Unexpected initial panel source')
    launches = [json.loads(s) for s in log.splitlines() if s.startswith('{')]
    launches = [r for r in launches if 'command' in r]
    scripts = ['panel.py'] * int(not mode) + ['train.py', 'train.py', 'panel.py']
    require([PurePosixPath(r['command'][3]).name for r in launches] == scripts, 'Unexpected training launches')
    blocks, budgets = [], []
    for i, step in enumerate(experiment['steps'], start=int(not mode)):
        record = read(root / f"scratch-{step['end']}.json")
        check_launch(launches[i], fixed, step, arm, record['log'], source='memory-source', extra=extra)
        lines = (root / record['log']).read_text('utf8').splitlines()
        records = [json.loads(s) for s in lines if s.startswith('{')]
        check_log(records, step, STUDY.parameters, fork)
        metrics = stats(lines, gae=.8, memory_credit=mode)
        past = fixed['anchor']['models' if step['past'] == START else 'past']['scratch']
        sha = checkpoints[str(root.name / f"scratch-{step['end']}.pt")]
        require(record == dict(metrics, **step, log=record['log'], sha256=sha, past_sha256=past)
                and record['assignments'] == assignments(fixed, step) and record['scheduled'] == BLOCK
                and record['incomplete'] == 0 and math.isfinite(record['max_kl']), 'Changed Memory training record')
        blocks.append(_block(records, record, launches[i]['time'], launches[i+1]['time'], fixed['games']))
    first, second = blocks
    require(second['prior_choices'] == first['prior_choices'] + 2 * first['choices'], 'Changed choice counter')
    digests = rollouts(root, experiment, 'scratch', verify_context=True, budgets=budgets)
    seconds = sum(b['seconds'] for b in blocks)
    wall = second['end'] - first['start']
    require(math.isfinite(wall) and wall > 0, 'Invalid training interval')
    timing = dict(games=END-START, wall_s=wall, trainer_s=seconds, games_per_hour=(END-START)*3600/wall,
                  trainer_games_per_hour=(END-START)*3600/seconds, choices=sum(b['choices'] for b in blocks),
                  assignments=[h for s in experiment['steps'] for h in assignments(fixed, s)],
                  rollout_hashes=digests, blocks=blocks, budgets=budgets, checkpoints=checkpoints)
    return timing, verified_panels(root, fixed, checkpoints, STUDY.reference)


def contrast(saved, seed, parent, left, right, timing, populations):
    """Validate the Memory-specific evidence before using the common paired score verifier."""
    first = timing[left]['rollout_hashes'][0]
    budget = dict(baseline=timing[left]['budgets'], fork=timing[right]['budgets'])
    evidence = dict(saved['lanes']['scratch'])
    require(evidence.pop('initial_rollout', None) == first == timing[right]['rollout_hashes'][0]
            and evidence.pop('training_blocks', None) == budget and set(saved['lanes']) == {'scratch'}
            and set(evidence) == {'treatment', 'before', 'after', 'rows'}, 'Wrong rollout or memory budgets')
    normalized = dict(evidence, initial_rollouts=[first, first], same_initial_rollout=True)
    return comparison(dict(saved, lanes=dict(scratch=normalized)), STUDY, parent, seed, left, right, first, populations)


def trial(attempt, pins, hashes, seed):
    timing, populations, arms, pairs = {}, {}, {}, {}
    for job in STUDY.jobs:
        name = f'{seed}-{job}'
        if name not in hashes:
            break
        if job.startswith('pair-'):
            _, left, right = job.split('-')
            _, _, log = snapshot(attempt, name, hashes[name])
            pairs[job] = contrast(json.loads(log), seed, pins[PARENT], left, right, timing, populations)
            continue
        arm = job.removeprefix('scratch-')
        t, (start, end) = arm_data(attempt, pins, hashes, seed, arm)
        if arm == 'base':
            baseline = start
            populations['initial'] = start[2]
        else:
            require(start[:2] == baseline[:2] and t['assignments'] == timing['base']['assignments']
                    and t['rollout_hashes'][0] == timing['base']['rollout_hashes'][0],
                    'Changed rollout, assignments, controls or starting panel')
        timing[arm], populations[arm] = t, end[2]
        arms[arm] = results(start[2], end[2], t['wall_s'])
    return dict(seed=seed, training_seed=STUDY.seeds[seed], training=timing, arms=arms, pairs=pairs,
                caps={k: sum(len(d.capped) for d in games) for k, games in populations.items()})


def report(attempt, controller, *, partial=False):
    hashes, pending = receipts(controller, attempt, partial)
    pins = plan(attempt.parent, pin=STUDY.manifest)
    trials = [trial(attempt, pins, hashes, seed) for seed in STUDY.seeds if seed + '-scratch-base' in hashes]
    if len(trials) == 2:
        a, b = [t['training']['base'] for t in trials]
        require(a['rollout_hashes'][0] != b['rollout_hashes'][0] and set(a['assignments']).isdisjoint(b['assignments']),
                'Reused rollout or training assignments')
    data = dict(queue=QUEUE, attempt=attempt.name, launch=STUDY.launch, checks=CHECKS, parent=pins[PARENT],
                rival=pins[RIVAL], archives=hashes, pending=pending, complete=not pending, trials=trials)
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
    parser.add_argument('--load', action='store_true')
    args = parser.parse_args()
    if args.preflight:
        if args.partial or args.load:
            parser.error('Preflight requires only the queue directory')
        print(json.dumps(preflight(args.path), allow_nan=False))
        return
    if args.partial and args.load:
        parser.error('Load summaries require complete results')
    data = report(args.path, args.controller, partial=args.partial)
    if args.load:
        data['load'] = training_load(args.path, data)
    display(data, args.json)


if __name__ == '__main__':
    main()
