"""Estimate changes in the value of choosing between the same two moves.

Later policies may favor other actions. Always report support for the
evaluated pair. Full-game Grow panel scores remain the strength test.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from turn_horizon import FIELD
from turn_precision import summarize
from turn_repeat_score import panel
from turn_scale import START, ORIGINAL, verify


def contrast(before, after, outcomes):
    require(all(before[key] == after[key] for key in ('index', 'corp', 'turn', 'root', 'prefix', 'live')),
            'Different Runner histories')
    if not before['root']:
        require(before['observer'] is after['observer'] is None, 'Unexpected choice')
        return dict(gain_pp=0., changed=0.)
    a, b = before['root']['moves']
    require(len(outcomes) == 3 and all(set(row) == {str(a), str(b)} for row in outcomes),
            'Expected three complete continuation pairs')
    effect = sum(int(row[str(b)]['winner'] == 'runner')-int(row[str(a)]['winner'] == 'runner')
                 for row in outcomes)/len(outcomes)
    p, q = [row['observer']['conditional'] for row in (before, after)]
    require(0 <= p <= 1 and 0 <= q <= 1, 'Bad conditional probability')
    return dict(gain_pp=100*(q-p)*effect, changed=abs(q-p))


def support(rows):
    roots = [r for r in rows if r['root']]
    require(roots and all(0 <= r['observer']['mass'] <= 1.000001 for r in roots), 'Invalid support')
    return dict(roots=len(roots), mass=sum(r['observer']['mass'] for r in roots)/len(roots),
                outside=sum(r['observer']['greedy'] not in r['root']['moves'] for r in roots))


def records(folder, grid, age, pin, data):
    raw = (folder/f'turn-scale-e1209-{age}-{grid}').read_bytes()
    proof = json.loads(raw)
    field = (folder/f'grow-field-e1201/through-{age}.json').read_bytes()
    lane = int(grid == 'b')
    table = json.loads(field)['panels']['grow-'+grid]
    require(sha256(field).hexdigest() == pin == proof['pin'] and proof['age'] == age
            and proof['grid'] == grid and proof['original'] == ORIGINAL
            and proof['seed'] == f'turn-horizon-e1199-repeat-{grid}'
            and proof['observer'] == table[f'lane{lane}-{age}']['sha'], 'Changed assignment')
    rows = proof['rows']
    verify(rows, [r[0] for r in data])
    if age == 0:
        require(all(r['observer']['probs'] == r['root']['probs'] and
                    r['observer']['greedy'] == r['root']['greedy'] for r in rows if r['root']),
                'Changed baseline distribution')
    return rows, proof['code'], sha256(raw).hexdigest()


def report(directory, age, pin):
    require(age in (0, 120, 240) and (pin == START) == (age == 0), 'Unexpected update')
    hashes, comparisons, first, second = {}, [], [], []
    common = None
    for grid in ('a', 'b'):
        data, receipts, _ = panel(directory, grid, 3)
        left, a, x = records(directory, grid, 0, START, data)
        right, b, y = records(directory, grid, age, pin, data)
        require(a == b and (common is None or a == common), 'Changed prefix worker')
        common = a
        hashes[grid] = dict(start=x, observer=y, outcomes=receipts)
        for before, after, (_, _, outcomes) in zip(left, right, data, strict=True):
            comparisons.append((before, contrast(before, after, outcomes)))
        first.extend(left)
        second.extend(right)
    groups = [('all', FIELD), ('transfer', FIELD[:2]), *((k, (k,)) for k in FIELD)]
    return dict(files=hashes, through=age, start=support(first), observer=support(second),
                panels={k: summarize([(r['index'], v) for r, v in comparisons if r['corp'] in foes])
                        for k, foes in groups})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('age', type=int, choices=(0, 120, 240))
    cli.add_argument('pin')
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
