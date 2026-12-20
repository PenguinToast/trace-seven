"""Measure dual-GPU launch cadence across adjacent 40-update trials.

Pass consecutive attempt folders in order. The last is only a boundary.
Read local controller logs, verified reports and closed terminal receipts.
Use the interval from the earliest of two launches to the corresponding
launch of the next experiment. Never sum overlapping learners or panels.
"""
import argparse
import json
from math import isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
import dual_queue
import heads_replicates as heads
import retire_rounds


def start(lines, jobs):
    events = [row.split() for row in lines if row.startswith('starting ')]
    require(len(events) == len(jobs) == 2 and {r[1] for r in events} == set(jobs)
            and all(len(r) == 6 and r[2:5] == ['restored', 'markers', '0']
                    and 0 < float(r[5]) < float('inf') for r in events), 'Expected two clean starts')
    return min(float(r[5]) for r in events)


def phases(totals, begin, closed, next_start):
    require(len(totals) == 2 and begin < closed <= next_start and all(
        r['games'] == 80*432 and 0 < r['seconds'] < r['through_panels_s'] for r in totals),
        'Expected two complete overlapping training clocks')
    seconds = next_start-begin
    training = sum(r['seconds'] for r in totals)/2
    evaluated = sum(r['through_panels_s'] for r in totals)/2
    other = closed-begin-evaluated
    require(other >= 0 and isfinite(seconds), 'Incompatible controller and worker clocks')
    games = totals[0]['games']
    return dict(games_per_device=games, seconds=seconds, training=training, evaluation=evaluated-training,
                other=other, handoff=next_start-closed, games_h=games*3600/seconds,
                training_games_h=games*3600/training)


def identity(attempt):
    root = attempt.parent.name
    spec = retire_rounds.window_reader(root).protocol()
    selection = (attempt/'selection.json').read_bytes()
    info = json.loads(selection)
    lines = (attempt/'campaign.log').read_text().splitlines()
    require(spec.root == root == info['project'] and info['plan'] == spec.launch
            and spec.rounds == 40 and info['attempt'] == attempt.name
            and lines[0] == f'dual plan {root} {spec.launch}' and lines[1] == 'attempt '+str(attempt),
            'Unexpected trial or placement')
    return spec, info, digest(selection), lines, start(lines, spec.seeds)


def report(attempts):
    result = {}
    require(len(attempts) >= 2 and len(attempts) == len(set(attempts)), 'Expected consecutive trials')
    prev = identity(attempts[0])
    for folder, successor in zip(attempts, attempts[1:]):
        spec, info, sha, lines, begin = prev
        prev = identity(successor)
        require(prev[1]['after'] == dict({k: v for k, v in info.items() if k != 'after'}, sha256=sha)
                and prev[1]['lease'] == info['lease'] and spec.root not in result, 'Broken handoff chain')
        receipt = heads.receipts(folder/'campaign.log', folder, study=spec)
        label = spec.root.split('-')[1]
        data = json.loads((folder/(label+'.verified.json')).read_bytes())
        end = {}
        for line in lines:
            parts = line.split()
            if parts[:1] and parts[0] in receipt and parts[1:2] == ['completed']:
                name = parts[0]
                require(len(parts) == 6 and parts[3] == '80' and parts[4] == receipt[name] and name not in end,
                        'Wrong terminal event')
                end[name] = float(parts[5])
        require(end.keys() == receipt.keys() and all(begin < t <= prev[-1] for t in end.values()),
                'Missing terminal time')
        totals = []
        for name, row in zip(spec.seeds, data['devices'], strict=True):
            require(row['job'] == name and not row['resumed'] and row['archive'] == receipt[name]
                    and dual_queue.digest(folder/(name+'.tar.gz')) == row['archive'],
                    'Missing or resumed archive')
            totals.append(row['totals'])
        result[spec.root] = phases(totals, begin, max(end.values()), prev[-1])
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempts', nargs='+', type=Path)
    print(json.dumps(report([p.resolve(strict=True) for p in parser.parse_args().attempts]), allow_nan=False))
