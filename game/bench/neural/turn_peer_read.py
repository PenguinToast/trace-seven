"""E1289. Audit proposal support and score the frozen peer intervention.

Use turn_peer_read.py .neural PINS... in A0 B0 A16 B16 A32 B32 job order.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import shutil
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from turn_course_read import read
import turn_peer as worker
import turn_peer_score as score
import turn_robust


def verify(batch, grid, start):
    schedule = worker.config(grid, start)
    require(batch['schedule'] == schedule and 0 < batch['elapsed'] < 86400, 'Different game schedule')
    jobs = schedule['jobs'][::len(worker.ARMS)]
    require(len(batch['rows']) == len(jobs), 'Partial batch')
    seen = 0
    for row, job in zip(batch['rows'], jobs, strict=True):
        require((row['grid'], row['index'], row['corp']) == (grid, job['index'], job['corp']),
                'Unexpected peer matchup')
        worker.check(row)
        for a in score.ARMS:
            result = row[a]
            seen += result['rows']
            if row['offers']:
                require(row['offers'][-1]['steps'] < result['steps'] and
                        len(row['offers']) <= result['rows'], 'Opening after end of game')
        steps = [f['steps'] for f in row['offers']]
        require(steps == sorted(set(steps)), 'Unordered offers')
    return seen


def load(directory, pins):
    jobs = [(g, offsets) for offsets in worker.OFFSETS for g in 'ab']
    require(len(jobs) == len(pins) == len(set(pins)) and worker.ARMS == score.ARMS and
            worker.game.FIELD == score.FIELD, 'Wrong jobs')
    require([v[0] for v in turn_robust.families()] ==
            [tuple(k.rsplit('-', 1)[0] for k in score.schedule(i)) for i in range(144)],
            'Changed development registrations')
    identities = {g: worker.evidence(g, shutil.which('bun')) for g in 'ab'}
    rows, records = [], {}
    for (grid, offsets), pin in zip(jobs, pins, strict=True):
        name = grid+'-'+str(offsets[0])
        root = directory/f'turn-peer-e1289-{name}'
        proof = read(root/'result.json', pin)
        require(proof['evidence'] == identities[grid] and
                set(proof['files']) == {f'{i}.json' for i in offsets}, 'Changed policy, worker or runtime')
        count, times = 0, []
        for i in offsets:
            file = f'{i}.json'
            batch = read(root/file, proof['files'][file])
            count += verify(batch, grid, i)
            times.append(batch['elapsed'])
            rows.extend(batch['rows'])
        require(count == proof['seen'] and len(proof['unique']) == 2 and
                all(0 < n <= count for n in proof['unique']), 'Unaccounted policy calls')
        records[name] = dict(pin=pin, seen=count, unique=proof['unique'], seconds=times)
    rows.sort(key=lambda row: (row['index'], row['grid'], score.FIELD.index(row['corp'])))
    return rows, records


def support(rows):
    """Where the two policies disagree, could ordinary exploration propose c?

    Reconstruct the unit-temperature distribution on the recorded visible
    menu. This holds the position fixed, including the preceding policy draws.
    """
    opened = [r for r in rows if r['root'] is not None]
    observed = [r['root'] for r in opened]
    follow = {}
    for k in 'abc':
        peer = [r[k+'1'] for r in opened]
        follow[k] = dict(
            changed=sum(v['first'] is not None for v in peer),
            first_next=sum(v['first'] is not None and v['first']['turn'] == x['turn']+1
                           for v, x in zip(peer, observed, strict=True)),
            main=[sum(bool(v['main'][i]) for v in peer) for i in range(2)],
            both_main=sum(all(v['main']) for v in peer))
    data = dict(games=len(rows), eligible=sum(bool(r['offers']) for r in rows),
                inspected=sum(len(r['offers']) for r in rows), opened=len(opened), follow=follow)
    if not opened:
        return data
    own, unit, peer, ranks = [], [], [], []
    for item in observed:
        a, b, c = item['moves']
        z = np.asarray(item['own'], dtype=np.float64)
        p = np.exp(z*.6)
        own.append(float(np.exp(z[c])))
        unit.append(float(p[c]/p.sum()))
        peer.append(float(np.exp(item['peer'][c])))
        order = np.argsort(-z, kind='stable').tolist()
        ranks.append(order.index(c)+1)
        require(c not in (a,b) and order[0] in (a,b), 'Expected omitted proposal')
    data.update(rank_two=ranks.count(2), median_rank=float(np.median(ranks)),
                different_kind=sum(x['kinds'][x['moves'][2]] not in
                                   [x['kinds'][a] for a in x['moves'][:2]] for x in observed),
                median_turn=float(np.median([x['turn'] for x in observed])))
    for name, values in (('own',own), ('unit',unit), ('peer',peer)):
        data[name] = dict(median=float(np.median(values)), mean=float(np.mean(values)),
                          below_one_percent=sum(v < .01 for v in values))
    return data


def report(directory, pins):
    rows, jobs = load(directory, pins)
    result = score.summarize(rows)
    result['jobs'] = jobs
    result['support'] = support(rows)
    result['by_grid'] = {g:support([row for row in rows if row['grid'] == g]) for g in 'ab'}
    require(result['support']['opened'] == result['panels']['all']['arms']['a0']['games_with_opportunity'],
            'Lost opportunities')
    return result


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('pins', nargs=6)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
