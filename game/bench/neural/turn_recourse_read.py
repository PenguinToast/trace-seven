"""E1287. Verify all continuation forks before scoring ordinary game wins.

Run turn_recourse_read.py .neural PINS... with result SHA-256s ordered
A0, B0, A16, B16, A32, B32. No partial schedules, no confirmation reads.
"""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from turn_course_read import read
import turn_recourse as experiment
import turn_recourse_score as scoring
import turn_robust


def verify_batch(batch, grid, start):
    schedule = experiment.config(grid, start)
    require(batch['schedule'] == schedule and 0 < batch['elapsed'] < 86400, 'Invalid worker batch')
    jobs = schedule['jobs'][::len(experiment.ARMS)]
    require(len(batch['rows']) == len(jobs), 'Incomplete batch')
    count = 0
    for row, job in zip(batch['rows'], jobs, strict=True):
        require((row['grid'],row['index'],row['corp']) == (grid,job['index'],job['corp']),
                'Different job or order')
        experiment.check(row)
        for arm in experiment.ARMS:
            out = row[arm]
            trials = out['counts']
            require(all(type(n) is int and n >= 0 for n in trials.values()) and
                    set(trials) <= {'live','sample','horizon','invalid','terminal'} and
                    trials.get('live',0) <= out['steps'], 'Unexpected input counts')
            count += trials.get('live',0)+trials.get('sample',0)
    return count


def load(directory, pins):
    jobs = [(grid,batch) for batch in experiment.OFFSETS for grid in 'ab']
    require(len(jobs) == len(pins) == len(set(pins)) and experiment.ARMS == scoring.ARMS and
            experiment.game.FIELD == scoring.FIELD, 'Wrong jobs')
    require([v[0] for v in turn_robust.families()] ==
            [tuple(k.rsplit('-', 1)[0] for k in scoring.schedule(i)) for i in range(144)],
            'Changed registration order')
    system = {g: experiment.evidence(g, shutil.which('bun')) for g in 'ab'}
    result, rows = {}, []
    for (grid, batch), pin in zip(jobs, pins, strict=True):
        tag = grid+'-'+str(batch[0])
        root = directory/f'turn-recourse-e1287-{tag}'
        proof = read(root/'result.json', pin)
        require(proof['evidence'] == system[grid] and set(proof['files']) == {f'{i}.json' for i in batch},
                'Different model, worker, runtime or files')
        total = 0
        seconds = []
        for start in batch:
            name = f'{start}.json'
            data = read(root/name, proof['files'][name])
            total += verify_batch(data, grid, start)
            seconds.append(data['elapsed'])
            rows.extend(data['rows'])
        require(total == proof['seen'] and 0 < proof['unique'] <= total, 'Unaccounted model evaluations')
        result[tag] = dict(pin=pin, seconds=seconds, seen=total, unique=proof['unique'])
    rows.sort(key=lambda r: (r['index'],r['grid'],scoring.FIELD.index(r['corp'])))
    return rows, result


def breakdown(rows):
    """Add contributions rather than selecting positions by later eligibility."""
    groups, inputs, forecasts = {}, Counter(), Counter()
    for r in rows:
        for arm in scoring.ARMS:
            inputs.update(r[arm]['counts'])
        if not r['a0']['roots']:
            tag = 'no opening'
        else:
            first = r['a0']['roots'][0]
            for label in ('paths','short'):
                choice = experiment.game.decision(dict(first,paths=first[label]))
                forecasts[label+'_missing'] += choice[1] is None
            forecasts['different'] += r['short_switch'] != r['switch']
            a, b = (len(r[arm]['roots']) == 2 for arm in ('a0','b0'))
            tag = ('both' if a and b else 'a only' if a else 'b only' if b else 'neither')
            for name in 'ab':
                if len(r[name+'1']['roots']) == 2:
                    x = r[name+'1']['roots'][1]
                    forecasts[name+'_missing'] += experiment.game.decision(x)[1] is None
                    forecasts[name+'_switched'] += x['moves'][0] != x['chosen']
        counts = groups.setdefault(tag, Counter())
        counts['games'] += 1
        a0,b0,a1,b1,a2,b2 = (int(r[arm]['winner']=='runner') for arm in scoring.ARMS)
        d = (b1-a1)-(b0-a0)
        counts['interaction'] += d
        counts['different'] += d != 0
        counts['reversed'] += (b1-a1)*(b0-a0) < 0
        counts['depth_interaction'] += (int(r['switch'])-int(r['short_switch']))*d
        counts['interaction_minus_coin'] += (b1-a1)-(b2-a2)
        if tag in ('no opening', 'neither'):
            require(a0 == a1 == a2 and b0 == b1 == b2, 'Divergence without replan')
    return dict(opportunities={k:dict(v) for k,v in groups.items()}, inputs=dict(inputs),
                forecasts=dict(forecasts))


def report(directory, pins):
    rows, jobs = load(directory, pins)
    r = scoring.summarize(rows)
    r['jobs'] = jobs
    r['checks'] = breakdown(rows)
    for name in ('interaction','depth_interaction','interaction_minus_coin'):
        require(sum(v[name] for v in r['checks']['opportunities'].values()) ==
                r['panels']['all']['contrasts'][name]['net'], 'Unexplained intervention')
    return r


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('pins', nargs=6)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
