"""E1248. Do repeated changes in the winner concentrate in certain opening choices?

Report on prior development games only. Basic runs are an observable
action kind. Other actions can also initiate a run. No routing or training.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from turn_repeat_score import FIELD, panel, signal

PINS = [
    'a729579c7e31fca038848a4ff6da3ac72a552300f715d330cccb0f6aa85545f5',
    'cd3d9bf41aacdf3412d2f9941d23098b5017f74d531a1aef422b60ec57f32833',
    '35c58ee311b6d132f648520deb0e7bb420e4257fd0eb10cbfa438ac62b9e6928',
    '4fb0fd82123f2ddff79ccd4e1cac36e310035917c583c05fdad001b30e6dec20',
    '40293e10c672defceac877c7b48095b2badb36c47552227f0a31dde4ac78b54d',
    '41518c08e96b689cab947ce4761ac4658c37619b18fd9d69fee7da47dbb5361d',
]


def row(ref, choices, futures):
    root = ref['root']
    if not root:
        return dict(index=ref['index'], rival=ref['corp'], runs=-1, turn=0, signal=0.,
                    split=0, next_gain=0, two_gain=0, run_gain=0, caps=0)
    a, b = root['moves']
    require(len(root['kinds']) == 2 and len(futures) == 3 and a != b
            and choices['four_next'] in (a,b) and choices['four_two'] in (a,b), 'Wrong paired moves')
    outcomes = [ref['actual'], *futures]
    deltas = [int(r[str(b)]['winner'] == 'runner')-int(r[str(a)]['winner'] == 'runner')
              for r in outcomes]
    # Original and three new paired futures estimate conditional signal.
    # Only the three fresh futures score rankings and direction.
    change = sum(deltas[1:])
    basic = [int(k == 'run') for k in root['kinds']]
    return dict(index=ref['index'], rival=ref['corp'], runs=sum(basic), turn=root['turn'],
                signal=signal(deltas), split=sum(abs(d) for d in deltas),
                next_gain=change*int(choices['four_next'] == b),
                two_gain=change*int(choices['four_two'] == b),
                run_gain=change*(basic[1]-basic[0]),
                caps=sum(x['kind'] != 'terminal' for r in outcomes for x in r.values()))


def difference(numerator, denominator, draws):
    require(denominator.sum() and (draws @ denominator > 0).all(), 'Empty group')
    return numerator.sum()/denominator.sum(), (draws @ numerator)/(draws @ denominator)


def interval(item):
    point, samples = item
    return [float(point), *np.quantile(samples, [.025,.975]).tolist()]


def summarize(rows, draws):
    idx = np.array([r['index'] for r in rows])
    basic = np.array([r['runs'] for r in rows])

    def counts(x):
        return np.bincount(idx, weights=x, minlength=144)

    def values(name):
        return np.array([r[name] for r in rows])

    def statistic(name, mask):
        return difference(counts(mask*values(name)), counts(mask), draws)

    selected = basic == 1
    rest = (basic == 0) | (basic == 2)
    primary = statistic('signal', selected)
    control = statistic('signal', rest)
    contrast = (primary[0]-control[0], primary[1]-control[1])
    result = dict(games=len(rows), caps=sum(r['caps'] for r in rows),
                  timing_vs_rest=interval(contrast), groups={})
    for n in (0,1,2):
        mask = basic == n
        result['groups'][n] = dict(roots=int(mask.sum()), splits=int(values('split')[mask].sum()),
                                   signal=interval(statistic('signal', mask)))
    # Untriggered games retain ordinary play, even when a game has no root.
    next_gain, two_gain = values('next_gain'), values('two_gain')
    for k, x in [('next',next_gain), ('two',two_gain), ('depth',two_gain-next_gain)]:
        result[k] = interval(difference(counts(100*selected*x), counts(np.full(len(rows),3)), draws))
    # Diagnostic orientation. Either action could be the one originally sampled.
    result['run_vs_other'] = interval(difference(counts(100*values('run_gain')), counts(3*selected), draws))
    return result


def report(folder):
    left, a, code = panel(folder, 'a', 3)
    right, b, other = panel(folder, 'b', 3)
    require(code == other and a+b == PINS, 'Changed archived continuations')
    rows = [row(*game) for game in left+right]
    require(len(rows) == 864 and sum(r['runs'] >= 0 for r in rows) == 817 and
            all(sorted(r['index'] for r in rows if r['rival'] == rival) == sorted(list(range(144))*2)
                for rival in FIELD), 'Incomplete grid')
    draws = np.random.default_rng(1248).multinomial(144, np.full(144, 1/144), 10000)
    return {name: summarize([r for r in rows if r['rival'] in rivals], draws)
            for name, rivals in [('all',FIELD), ('transfer',FIELD[:2]), *((k,(k,)) for k in FIELD)]}


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
