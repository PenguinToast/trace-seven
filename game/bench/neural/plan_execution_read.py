"""E1333. Read complete paired games and measure execution in real play.

Run plan_execution_read.py .neural PINS... in A0,B0,A16,B16,A32,B32 order.
Proof files and clocks are cumulative on each of the six workers.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import plan_execution as experiment
import plan_execution_score as scoring
from span_window import _bind
from turn_course_read import read
import turn_recourse_read
import turn_robust

COLLECTOR = 'c6381fab2574154357caa4b7e7024d73bb5231b507dbe8b1ce09f6aaf709ea52'
verify_batch = _bind(turn_recourse_read.verify_batch, experiment=experiment)


def field():
    require(experiment.ARMS == scoring.ARMS and experiment.game.FIELD == scoring.course.FIELD,
            'Different treatment order')
    require([v[0] for v in turn_robust.families()] ==
            [tuple(k.rsplit('-', 1)[0] for k in scoring.course.schedule(i)) for i in range(144)],
            'Changed deck order')
    system = {g: experiment.evidence(g, shutil.which('bun')) for g in 'ab'}
    require(all(x['code']['plan_execution.py'] == COLLECTOR for x in system.values()),
            'Changed collector')
    return system


def load(folder, pins):
    jobs = [(grid, first) for first in (0, 16, 32) for grid in 'ab']
    require(len(jobs) == len(pins) == len(set(pins)), 'Missing or repeated shard')
    system = field()
    rows, workers = [], {}
    for (grid, first), pin in zip(jobs, pins, strict=True):
        tag = grid+'-'+str(first)
        root = folder/f'{experiment.LABEL}-{tag}'
        proof = read(root/'result.json', pin)
        starts = range(first, 144, 48)
        require(proof['evidence'] == system[grid] and set(proof['files']) == {f'{s}.json' for s in starts},
                'Changed evidence or assignment')
        total, unique, elapsed = 0, 0, []
        for start in starts:
            name = f'{start}.json'
            data = read(root/name, proof['files'][name])
            requested = verify_batch(data, grid, start)
            total += requested
            require(data['evidence'] == system[grid] and data['seen'] == total
                    and 0 < data['unique']-unique <= requested, 'Bad batch or network rows')
            unique = data['unique']
            elapsed.append(data['elapsed'])
            rows.extend(data['rows'])
        require((total, unique) == (proof['seen'], proof['unique']), 'Incomplete inference log')
        workers[tag] = dict(pin=pin, seen=total, unique=unique, seconds=elapsed)
    rows.sort(key=lambda r: (r['index'], r['grid'], experiment.game.FIELD.index(r['corp'])))
    return rows, workers


def execution(rows):
    """All windows, including those without a matching future move."""
    result = {}
    for arm in experiment.DEPTH:
        roots = [root for row in rows for root in row[arm]['roots']]
        item = dict(windows=len(roots), fallbacks=sum(experiment.game.decision(r)[1] is None for r in roots),
                    switched=sum(r['chosen'] != r['moves'][0] for r in roots))
        for k, horizon in enumerate(('same', 'next')):
            opportunities = [r for r in roots if r['follow'][k]]
            counters = [r['agreement'][k] for r in opportunities]
            total, common, chosen, base = [sum(x[j] for x in counters) for j in range(4)]
            item[horizon] = dict(windows=len(opportunities), choices=sum(r['follow'][k] for r in roots),
                                 changed=sum(r['changed'][k] for r in roots), comparisons=total,
                                 common=common, planned_matches=chosen, ordinary_matches=base)
        result[arm] = item
    result['divergences'] = {a+'-'+b: sum(r['first_change'][a+'-'+b] is not None for r in rows)
                             for b, a in scoring.CONTRASTS}
    return result


def report(folder, pins):
    rows, workers = load(folder, pins)
    summary = scoring.report(rows)
    require(sum(x['rows'] for x in summary['panels']['all']['arms'].values()) ==
            sum(x['seen'] for x in workers.values()), 'Unmatched scoring totals')
    return dict(summary, workers=workers, execution=execution(rows))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('pins', nargs=6)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
