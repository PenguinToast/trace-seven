"""E1245. Compare fixed-capacity value corrections learned on earlier self-play.

Use turn_critic_score.py .neural with one BLAS thread. The reported loss
is on unseen game indices, conditional on these regressions and players.
"""
from argparse import ArgumentParser
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from plan_features import main_menu
import turn_critic
import turn_critic_data as data


PIN = '161453e7bf18613dc6f017000960379c14c387e8f7fe6189fc1ee389b1a06c8c'
MODELS = ('frozen', 'ordinary', 'turn', 'terminal')


def first_menu(turn, main):
    hit = np.flatnonzero(main)
    start = np.zeros(len(main), dtype=bool)
    if len(hit):
        start[hit[0]] = True
        start[hit[1:]] = np.diff(turn[hit]) > 0
    return start


def fit(x, target, test):
    """Ridge on signed residuals, train-only centering and an unpenalized intercept."""
    mean, scale = x.mean(0), x.std(0)
    scale[scale == 0] = 1
    x = (x-mean)/scale
    gram = x.T @ x
    intercept = target.mean(0)
    weights = np.linalg.solve(gram + np.eye(len(gram))*np.trace(gram)/16, x.T @ (target-intercept))
    return intercept + ((test-mean)/scale) @ weights


def compare(games, state, n, size):
    """Hold all sibling policies on an opening together. Never fit on their future."""
    indices, values, labels, wins, main, first = [], [], [], [], [], []
    offset = 0
    for i, ((v, y, clock), count) in enumerate(zip(games, n, strict=True)):
        rows = state[offset:offset+count]
        require(len(v) == count > 0 and np.array_equal(clock, rows[:,[2,1]]), 'Different clock or tape')
        offset += count
        index = i % size
        menu = main_menu(rows)
        main.append(menu)
        first.append(first_menu(clock[:,0], menu))
        indices.append(index)
        values.append(v)
        if index % 3:
            ordinary, turn = turn_critic.estimate(v, clock[:,0], menu, y)
            labels.append(np.column_stack((ordinary, turn, np.full(len(v), y))))
        else:
            wins.append(np.full(len(v), y))
    require(offset == len(state) and len(n) == 4*size, 'Incomplete training source')
    v = np.concatenate(values).astype(np.float64)
    idx = np.repeat(indices, n)
    use = idx % 3 != 0
    start = np.concatenate(first)
    x = np.column_stack((np.arcsinh(state.astype(np.float64)), v, v*v, v**3, np.concatenate(main), start))
    delta = fit(x[use], np.concatenate(labels)-v[use,None], x[~use])
    pred = np.column_stack((v[~use], (v[~use,None]+delta).clip(-1,1)))
    require(np.isfinite(pred).all(), 'Nonfinite output')
    return idx[~use]//3, start[~use], np.concatenate(wins), pred


def paired(idx, wins, pred, draws):
    """Brier losses per decision. Cluster by original opening, including empty groups."""
    def total(weights=None):
        return np.bincount(idx, weights, minlength=draws.shape[1])

    losses = ((pred-wins[:,None])/2)**2
    sums = np.stack([total(col) for col in losses.T], axis=1)
    count = draws @ total()
    require(np.all(count > 0), 'Missing choices')
    scores = losses.mean(axis=0)
    samples = (draws @ sums)/count[:,None]
    result = dict(rows=len(idx), brier=dict(zip(MODELS, scores.tolist())), contrasts={})
    for i,j in ((1,0),(2,0),(2,1),(3,1),(2,3)):
        lo, hi = np.quantile(samples[:,i]-samples[:,j], [.025,.975])
        result['contrasts'][MODELS[i]+'-'+MODELS[j]] = [float(scores[i]-scores[j]),float(lo),float(hi)]
    return result


def report(folder):
    raw = regular(folder/'critic-states-e1245.npz').read_bytes()
    require(sha256(raw).hexdigest() == PIN, 'Different replay')
    with np.load(BytesIO(raw), allow_pickle=False) as src:
        idx, first, wins, pred = compare(data.records(folder), src['state'], src['n'], 430)
    require(first.sum() == 8983 and len(np.unique(idx)) == 144, 'Wrong split')
    draws = np.random.default_rng(1245).multinomial(144, np.full(144, 1/144), 10000)
    return dict(first=paired(idx[first], wins[first], pred[first], draws),
                all=paired(idx, wins, pred, draws), pin=PIN, games=576)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
