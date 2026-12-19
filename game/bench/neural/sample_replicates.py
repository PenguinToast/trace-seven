"""Verify E344's matched full and sampled Scratch PPO runs from terminal receipts."""
import argparse
from itertools import combinations
import json
from pathlib import Path
from statistics import fmean
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
from bounded_replicates import SAMPLE, SAMPLE_REGISTRATIONS
from dual_report import digest, require
import heads_replicates as heads
from link_replicates import points
from scorecard import FINAL, TRANSFER, paired


PAIRS = tuple(combinations(SAMPLE.arms, 2))


def coverage(runs, openings):
    """Use audited counts for throughput. Show the actual work for both PPO passes."""
    require(runs.keys() == openings.keys() == SAMPLE.arms.keys()
            and all(value == openings['control'] for value in openings.values()),
            'Unmatched initial rollout, repair, schedule or credit')
    reference = runs['control']['coverage']
    for arm, stats in runs.items():
        passes = stats['coverage']
        require(len(passes) == 2 * SAMPLE.rounds and stats['games'] == 432 * SAMPLE.rounds,
                'Incomplete sampling trial')
        steps = sum(p['steps'] for p in passes)
        choices = sum(p['choices'] for p in passes)
        receipts = [p['receipt'] for p in passes]
        if arm == 'control':
            require(all(r is None for r in receipts) and choices == 2 * stats['decisions'],
                    'Expected full PPO control')
            population = steps
            sample = {}
        else:
            require(all(r and r['mode'] == arm for r in receipts)
                    and sum(r['population_choices'] for r in receipts) == 2 * stats['decisions']
                    and all((r['population_steps'], r['population_choices']) ==
                            (p['steps'], p['choices']) for r, p in zip(receipts[:2], reference[:2], strict=True)),
                    'Sampled population differs from accepted tapes')
            population = sum(r['population_steps'] for r in receipts)
            require(steps < population and choices <= 2 * stats['decisions'],
                    'Overstated sampled coverage')
            sample = {key: sum(r[key] for r in receipts)
                      for key in ('population_blocks', 'selected_blocks', 'batches')}
        stats['ppo_work'] = dict(steps=steps, choices=choices, population_steps=population,
                                 population_choices=2 * stats['decisions'],
                                 step_fraction=steps / population,
                                 choice_fraction=choices / (2 * stats['decisions']), **sample)
    for u, p in zip(runs['uniform']['coverage'][:2], runs['priority']['coverage'][:2], strict=True):
        require(all(u['receipt'][k] == p['receipt'][k] for k in ('population_blocks', 'selected_blocks', 'batches')),
                'Changed opening minibatches')


def results(evaluated, runs, order, recorded, *, protocol=SAMPLE):
    # Execution is reversed for the second seed. Contrasts stay in design order.
    contrasts = tuple(combinations(protocol.arms, 2))
    pairs = [('full', 'direct'), *((a, b) for b in order for a in ('full', 'direct')), *contrasts]
    expected = [dict(before=a, treatment=b, rows=list(heads.compare(evaluated[a], evaluated[b]))) for a, b in pairs]
    require(expected == recorded, 'Changed development contrasts')
    deals = evaluated['direct'][1]
    require(len(deals) == len({tuple(d.families) for d in deals}) == 144
            and all(len({d.families[j] for d in deals}) == 12 for j in (0, 1)),
            'Expected a complete development family grid')
    for suffix in ('-mid', ''):
        panels = {arm: evaluated[arm+suffix] for arm in protocol.arms}
        gains = {arm: list(heads.compare(evaluated['direct'], p, field=True)) for arm, p in panels.items()}
        differences = {a+'-'+b: list(heads.compare(panels[a], panels[b], field=True)) for a, b in contrasts}
        for i, base in enumerate(gains['control']):
            seat, group = base['seat'], base['opponent']
            rivals = TRANSFER if group == 'transfer' else tuple(group.split('+'))
            rates = {}
            for arm, rows in gains.items():
                gain = points(rows[i])
                stats = runs[arm]
                # Terminal wall clock includes saves and restarts. A midpoint has no
                # independent end-to-end clock and gets no extrapolated hourly rate.
                if not suffix:
                    gain.update(pp_per_1000_games=gain['pp'] * 1000 / stats['games'],
                                pp_per_training_hour=gain['pp'] * 3600 / stats['wall_s'])
                rates[arm] = gain
            yield dict(at_games=runs['control']['games'] // (2 if suffix else 1), seat=seat,
                       opponent=group, games=base['games'], direct=base['before'],
                       hard_control=paired(deals, seat, rivals)['hard_wins'],
                       wins={arm: rows[i]['after'] for arm, rows in gains.items()}, since_direct=rates,
                       differences={pair: points(rows[i]) for pair, rows in differences.items()})


def trial(attempt, job, pins, sha, *, protocol=SAMPLE, registrations=SAMPLE_REGISTRATIONS, check=coverage,
          load=False):
    name, cache = job['name'], {}
    stamps = {} if load else None
    files, hashes = heads.read_archive(attempt / (name+'.tar.gz'), job, sha, cache_hashes=cache, extended=True,
                                       stamps=stamps)
    queue, study, args, order = bounded.provenance(job, pins, files, hashes, protocol=protocol)
    rounds = heads.workload(files['workload.json'], name, protocol, links='current')
    ordered = json.dumps([r['pairs'] for r in rounds], separators=(',', ':')).encode()
    require(digest(ordered) == registrations, 'Changed registration order')
    runs, openings = {}, {}
    for arm in order:
        runs[arm], openings[arm] = bounded.training(files, hashes, queue, arm, study['performance'][arm],
                                                    rounds, args['training_seed'], protocol=protocol)
    check(runs, openings)
    mid = {a+'-mid': hashes[f'{a}/{protocol.rounds//2-1:04d}.pt'] for a in order}
    require(len(set(mid.values()) | set(study['checkpoints'].values()) | {queue['past']}) == 9,
            'Repeated training checkpoint')
    evaluated = bounded.panels(files, cache, study, args, queue['past'], protocol=protocol, midpoints=mid)
    result = dict(
        name=name, seed=args['training_seed'], deals=args['deals'], archive=sha, device=queue['device'],
        order=order, checkpoints=study['checkpoints'], midpoints=mid, workload=study['workload'],
        past=queue['past'], controls=evaluated['full'][0]['controls'], training=runs,
        opening={k: openings['control'][k] for k in ('rollout', 'behavior', 'actions')},
        capped_nonwins={k: sum(len(d.capped) for d in games) for k, (_, games) in evaluated.items()},
        rows=list(results(evaluated, runs, order, study['comparisons'], protocol=protocol)))
    if load:
        from native_activity import measure, panel_work, windows
        slot = list(protocol.seeds).index(name)
        result['load'] = measure(attempt/'load.jsonl', slot, windows(files, stamps, order, protocol.rounds))
        result['panel_work'] = panel_work(files, order, heads.GAMES)
    return result


def report(attempt, controller, *, protocol=SAMPLE, registrations=SAMPLE_REGISTRATIONS, check=coverage,
           load=False):
    jobs, pins = heads.plan(attempt.parent, study=protocol)
    hashes = heads.receipts(controller, attempt, study=protocol)
    a, b = [trial(attempt, j, pins, hashes[j['name']], protocol=protocol, registrations=registrations,
                  check=check, load=load) for j in jobs]
    require(all(a['checkpoints'][k] == b['checkpoints'][k] for k in ('full', 'direct'))
            and a['past'] == b['past'] and a['order'] == b['order'][::-1]
            and a['workload'] != b['workload'] and a['opening']['rollout'] != b['opening']['rollout']
            and all(a['controls'][k] != b['controls'][k] for k in FINAL),
            'Expected shared initial weights, separate seeds and reversed order')
    summary = []
    for x, y in zip(a['rows'], b['rows'], strict=True):
        meta = {k: x[k] for k in ('at_games', 'seat', 'opponent', 'games')}
        require(all(v == y[k] for k, v in meta.items()), 'Unmatched development panels')
        for pair in x['differences']:
            values = [r['differences'][pair]['pp'] for r in (x, y)]
            summary.append(dict(**meta, pair=pair, mean_pp=fmean(values), range_pp=sorted(values)))
    return dict(repeats=[a, b], registrations=registrations, summary=summary)


def show(data):
    for run in data['repeats']:
        for arm, train in run['training'].items():
            print(run['name'], arm, round(train['games_per_hour']), 'games/h',
                  round(train['decisions_per_second']), 'decisions/s',
                  f"{train['ppo_work']['choice_fraction']:.1%} of two full passes")
    for row in data['summary']:
        print(row['at_games'], row['seat'], row['opponent'], row['pair'],
              f"{row['mean_pp']:+.2f} pp", [round(v, 2) for v in row['range_pp']])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path, required=True)
    parser.add_argument('--json', action='store_true')
    parser.add_argument('--load', action='store_true', help='Attribute interior GPU polls by phase')
    args = parser.parse_args()
    if args.load and not args.json:
        parser.error('Use --load with --json')
    data = report(args.attempt, args.controller, load=args.load)
    if args.json:
        print(json.dumps(data, allow_nan=False))
        return
    show(data)


if __name__ == '__main__':
    main()
