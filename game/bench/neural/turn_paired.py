"""Check both E1199 reports and cluster every comparison by physical matchup."""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from plans_field import paired
from turn_horizon import ARMS, FIELD, HORIZONS, TURNS, report, select


def decode(path, pins):
    raw = path.read_bytes()
    pins[path.name] = sha256(raw).hexdigest()
    return json.loads(raw)


def checked(folder, grid, count, tag):
    pins = {}
    header = decode(folder/'result.json', pins)
    ev = header['evidence']
    seed = f'turn-horizon-e1199-{tag}-{grid}'
    require(ev['seed'] == seed and ev['games'] == count and ev['batch'] == 16 and ev['worlds'] == 2,
            'Unexpected forecast study')
    rows = [r for i in range(0, count, 16) for r in decode(folder/f'{i}.json', pins)]
    order = [(i, foe, TURNS[(i + int(grid == 'b')) % 2]) for i in range(count) for foe in FIELD]
    require([(r['index'], r['corp'], r['turn']) for r in rows] == order, 'Unpaired development schedule')
    for row in rows:
        root = row['root']
        paths = {(p['end']['candidate'], p['end']['world']): p for p in row['paths']}
        require(len(paths) == len(row['paths']) and (root or not paths), 'Repeated or extra sample')
        choices, scores = select(root, paths, 2) if root else (dict.fromkeys(ARMS, -1), None)
        require(choices == row['choices'] and scores == row['scores'], 'Changed horizon rank')
        actual = row['actual']
        require(set(actual) == {str(i) for i in (root['moves'] if root else [-1])}
                and all(t['kind'] == 'terminal' and t['winner'] in ('runner', 'corp')
                        and str(t['candidate']) == k for k, t in actual.items())
                and all(row[h] == actual[str(a)] for h, a in choices.items()), 'Incomplete actual outcomes')
    require(report(rows) == header['summary'], 'Mismatched report')
    return rows, ev, pins


def compare(left, right, tag):
    count = {'pilot': 48, 'repeat': 144}[tag]
    a, e, pins = checked(left, 'a', count, tag)
    b, f, other = checked(right, 'b', count, tag)
    require(dict(e, seed=f['seed'], pins=f['pins']) == f and e['pins']['report'] == f['pins']['report']
            and e['pins']['runner'] != f['pins']['runner'], 'Unmatched policies or runtime')
    rows = a+b
    comparisons = {}
    # Both chance draws, both policies and all opponents on a given physical
    # matchup travel together. These intervals condition on trained policies.
    for key, items in [('all', rows), ('medium_guarded', [r for r in rows if r['corp'] != 'hard']),
                       *((name, [r for r in rows if r['corp'] == name]) for name in FIELD)]:
        comparisons[key] = {f'{choice}-{control}': paired(items, choice, control)
                            for choice in HORIZONS for control in ('sampled', 'greedy', 'next')
                            if choice != control}
    return dict(summary=report(rows), comparisons=comparisons, files=dict(a=pins, b=other),
                kinds=Counter(p['end']['kind'] for r in rows for p in r['paths']))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('left', type=Path)
    cli.add_argument('right', type=Path)
    cli.add_argument('tag', choices=('pilot', 'repeat'))
    print(json.dumps(compare(**vars(cli.parse_args())), allow_nan=False, sort_keys=True))
