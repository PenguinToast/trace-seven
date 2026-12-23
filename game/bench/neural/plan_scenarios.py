"""E1525. Does evidence for a Runner choice carry across sampled scenarios?

Use E1517 forecasts only, without game results. Separate the two opening
options, the eight follow-ups per opening, and their interaction.
"""
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import click_sequence as source
from checkpoint_window import require
from response_grid import resample
from turn_robust import families


PIN = 'abbdd0465a9df550bb2f34eea5286315c4a65f09974e228a6673f7777dc3dd18'
SPLITS = tuple((n, np.asarray(list(combinations(range(4), n)))) for n in (1, 2, 3))


def moments(x):
    """[start, menu, choice, world]. Remove shifts of the entire menu.

    The ordered distinct-world product estimates the component of
    candidate score spread shared across draws. Never clip negative
    sample estimates. Equal weight to each scheduled start.
    """
    y = x-x.mean(axis=2, keepdims=True)
    total = (y*y).mean((1, 2, 3))
    cross = ((y.sum(-1)**2 - (y*y).sum(-1))/12).mean((1, 2))
    return total, cross


def predictions(x):
    """Average all splits within one start. Compare to the first option."""
    result = []
    for n, splits in SPLITS:
        fit = x[..., splits].mean(axis=-1)
        test = (x.sum(axis=-1, keepdims=True)-fit*n)/(4-n)
        pick = fit.argmax(axis=2, keepdims=True)
        for group in (fit, test):
            delta = np.take_along_axis(group, pick, axis=2) - group[:, :, :1]
            result.append(delta.mean((1, 2, 3)))
    return np.stack(result, axis=1)


def components(table):
    require(table.shape[1:] == (16, 4) and (np.abs(table) <= 1).all(), 'Bad E1517 matrix')
    # Signed-value differences to win points. Centering removes the offset.
    x = 50*table.reshape(-1, 2, 8, 4)
    opening = x.mean(axis=2)[:, None]
    common = x.mean(axis=1, keepdims=True)
    interaction = x-common
    return dict(opening=opening, follow=x, common=common, interaction=interaction)


def interval(center, values):
    return [round(float(v), 5) for v in (center, *np.quantile(values, [.025, .975]))]


def panel(table, weights):
    out = {}
    for name, x in components(table).items():
        total, cross = moments(x)
        observations = np.column_stack((total, cross, predictions(x)))
        # Collapse siblings on the same deal, with the same weights across
        # all simulations and every split. The input is sorted by deal.
        cells = observations.reshape(144, -1, 8).mean(axis=1)
        sample = weights @ cells
        means = cells.mean(0)
        require(np.all(sample[:, 0] > 0), 'Degenerate menu sample')
        row = dict(rms_pp=float(np.sqrt(means[0])),
                   shared_percent=interval(100*means[1]/means[0], 100*sample[:, 1]/sample[:, 0]))
        if name in ('opening', 'follow'):
            row['by_worlds'] = {n: dict(fit=interval(means[2*n], sample[:, 2*n]),
                                        test=interval(means[2*n+1], sample[:, 2*n+1])) for n in (1, 2, 3)}
        out[name] = row
    return out


def forecasts():
    files = sorted(source.OUTPUT.glob('*.json'))
    digest = sha256()
    for path in files:
        digest.update(path.name.encode()+b'\0'+sha256(path.read_bytes()).digest())
    require(len(files) == 288 and digest.hexdigest() == PIN, 'Wrong E1517 panel')
    rows = {}
    for path in source.OUTPUT.glob('*.preview.json'):
        for r in json.loads(path.read_bytes())['rows']:
            key = r['index'], r['grid'], r['corp']
            require(key not in rows and (r['two'] is not None or r['issue'] == 'no-root'), 'Wrong start')
            rows[key] = [r[h] if r[h] is not None else np.zeros((16, 4)) for h in ('one', 'two')]
    require(len(rows) == 864, 'Missing forecasts')
    return rows


def report():
    rows = forecasts()
    _, weights = resample(families(), draws=10000)
    groups = {}
    for label, foes in [('transfer', source.FIELD[:2]), ('hard', source.FIELD[2:])]:
        x = np.asarray([rows[i, g, f] for i in range(144) for g in 'ab' for f in foes])
        groups[label] = {h: panel(x[:, j], weights) for j, h in enumerate(('one', 'two'))}
    return groups


if __name__ == '__main__':
    print(json.dumps(report(), sort_keys=True, allow_nan=False))
