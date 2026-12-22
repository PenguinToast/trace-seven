"""E1307. Read complete, hash-checked training and evaluation fields from operator game/.

Pass a JSON object of published report digests, keyed by the six arms.
Wins include all 430 pairs, even when no moves change. These are new draws
on training registrations against one frozen self-play Corp, not Hard scores.
"""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import option_field as study
from option_pairs import compare


def games(data):
    n = data['games']
    results = []
    for i, (end, audit, trace, mains) in enumerate(zip(
            data['ends'], data['audits'], data['trace'], data['mains'], strict=True)):
        require(audit['deal'] == i == end['i'] and end['steps'] == audit['steps']
                and end['winner'] == audit['winner'] and end['winner'] in ('corp', 'runner')
                and end['forced_passes'] == audit['passes'] == end['steps']-len(trace),
                'Disagreement with independent replay')
        results.append(dict(winner=end['winner'], steps=end['steps'], digest=audit['digest'],
                            trace=trace, mains=mains))
    require(len(results) == n and sum(g['winner'] == 'runner' for g in results) == data['wins']
            and sum(g['steps'] for g in results) == data['steps'], 'Invalid game totals')
    return results


def average(logs, key, stage):
    cells = [log[key][stage] for log in logs]
    n = sum(row['count'] for row in cells)
    require(n > 0 and all(row.keys() == cells[0].keys() for row in cells), 'Incomplete plan diagnostics')
    return dict(count=n, **{name: sum(row[name]*row['count'] for row in cells if row['count'])/n
                            for name in cells[0] if name != 'count'})


def read(root, pin, arm, parent, spec, pairs, *, learning_pin=None):
    dest = study.directory(root, arm)
    result = json.loads(study.pilot.checked(dest/'report.json', pin))
    require(result['inputs'] == study.training_pins(arm, learning_pin) and result['parent'] == parent and result['arm'] == arm
            and result['actor'] == study.pilot.ACTOR, 'Different field')
    logs, rows = result['summary'], []

    def get(name):
        return json.loads(study.pilot.checked(dest/name, result['files'][name]))

    for start, log in zip(range(0, study.DEALS, study.N), logs, strict=True):
        assignment = study.field(spec, pairs, start)
        require(get(f'work-{start}.json') == assignment, 'Wrong registrations or shuffle')
        data = get(f'accepted-{start}.json')
        require(log['start'] == start and log['wins'] == data['wins']
                and log['games'] == data['games'] == assignment['games'] and 0 <= log['error'] < .0001,
                'Different block or changed behavior')
        part = games(data)
        mains = [m for g in part for m in g['mains']]
        require(len(mains) == log['mains'] and sum(m[-1] for m in mains) == log['plans']
                and Counter(m[3] for m in mains if m[-1]) == Counter(dict(enumerate(log['options']))),
                'Inconsistent decisions')
        if arm in ('hold', 'reset', *study.EXTRA):
            require(all(log[k]['all']['count'] == len(mains) and log[k]['first']['count'] == log['plans']
                        for k in ('own', 'other')), 'Missing diagnostics')
        rows.extend(part)
    require(len(rows) == study.DEALS, 'Missing games')
    summary = dict(wins=sum(row['wins'] for row in logs), steps=sum(g['steps'] for g in rows),
                   seconds=result['seconds'], max_error=max(row['error'] for row in logs),
                   movement=sum(row['movement']*row['mains'] for row in logs)/sum(row['mains'] for row in logs))
    if arm in ('hold', 'reset', *study.EXTRA):
        for key in ('own', 'other'):
            summary[key] = {stage: average(logs, key, stage) for stage in ('first', 'later', 'next', 'all')}
        stat = summary['own']
        summary['bits_per_plan'] = stat['all']['history_bits']*stat['all']['count']/stat['first']['count']
        summary['next_bits_per_plan'] = stat['next']['history_bits']*stat['next']['count']/stat['first']['count']
    return rows, summary


def report(pins, *, extra=None):
    root = study.cpu()
    spec, pairs, deals = study.schedule(root)
    parent = list(study.pilot.observers(root, study.SLOT))[-1][1]
    extra = extra or {}
    require(set(extra) <= study.EXTRA.keys(), 'Unrecognized extra policy')
    study.heads(root, parent, spec, pairs, extra=extra)
    arms = (*study.ARMS, *extra)
    require(set(pins) == set(arms) and len(set(pins.values())) == len(pins), 'Missing or repeated reports')
    rows, summary = {}, {}
    for arm in arms:
        rows[arm], summary[arm] = read(root, pins[arm], arm, parent, spec, deals,
                                      learning_pin=extra.get(arm))
    changes = {arm: compare(rows['hold'], rows[arm], redraw=arm == 'redraw')
               for arm in arms if arm != 'hold'}
    result = dict(inputs=pins, arms=summary, hold_minus=changes,
                  plain_minus_parent=compare(rows['plain'], rows['parent']))
    if extra:
        result['training'] = extra
        result['versus_plain'] = {arm: compare(rows[arm], rows['plain']) for arm in extra}
        if set(extra) == study.EXTRA.keys():
            result['grouped_minus_average'] = compare(rows['grouped'], rows['average'])
    return result


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('pins', type=json.loads)
    cli.add_argument('--extra', type=json.loads, help='Mapping of extra arm names to training digests')
    args = cli.parse_args()
    print(json.dumps(report(args.pins, extra=args.extra), sort_keys=True, allow_nan=False))
