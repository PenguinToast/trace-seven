"""E635. Does better agreement after removing the final TD jump transfer to outcomes?

From game/ run terminal_direction.py DIR a --prepare (then b) before
removing the E632 activation tables. Repeat without --prepare from the
small score archives. No game result or later observation enters the agent.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from action_control import games
from dual_report import require
from seat_reproducibility import phase_index, SEATS
from step_fit import data, FOLDS, WIDTH
from td_attribution import LAGS, JUMPS


PINS = {
    'a': 'b426813c3b29a25e0ff7d3ecb6b1d9fbe0e31f5c4ad27719c1b43db56f7065c8',
    'b': '2a321fb24beb0a961eea01df9982d812e819114afd596f8bada8412c5779c160',
}
ARMS = ('gae', 'without_final_jump', 'first_jump')


def terminal(tape, phase, original):
    """The alternative target on every main menu is signed outcome minus prior value."""
    rows, value = tape[2:4]
    target = np.zeros_like(original)
    for seat in range(len(SEATS)):
        take = np.flatnonzero(rows[:, 1] == seat)
        order = take[rows[take, 0].argsort(kind='stable')]
        start = 0
        for game, gae, x, _, _ in games(tape, seat):
            part = order[start:start+len(gae)]
            start += len(gae)
            main = part[phase[part] == 0]
            chosen = x[phase[part] == 0]
            require((rows[part, 0] == game).all() and np.allclose(
                chosen.T @ gae[phase[part] == 0], original[game, seat], rtol=0, atol=1e-10),
                'Different main-action gradient')
            target[game, seat] = chosen.T @ (rows[main, 4].astype(float)-value[main])
        require(start == len(order), 'Missing verification rows')
    return target


def score(ids, gradients, outcomes, draws=4000):
    """Train a unit direction on four folds. Project the fifth's terminal score.

    Resample entire registration groups within each fold. All repeats of
    one matchup, both lanes and all variants share a bootstrap draw.
    Refit the directions inside every draw.
    """
    require(gradients.ndim == 3 and gradients.shape[:2] == (len(ids), len(ARMS))
            and outcomes.shape == gradients[:, 0].shape and np.isfinite(outcomes).all()
            and np.isfinite(gradients).all(), 'Different scoring populations')
    groups, index = np.unique(ids, return_inverse=True)
    total = np.zeros((len(groups), len(ARMS)+1, outcomes.shape[-1]))
    np.add.at(total[:, :-1], index, gradients)
    np.add.at(total[:, -1], index, outcomes)
    counts = np.bincount(index)
    rng = np.random.default_rng(635)
    fold_draws, sizes = [], []
    for k in range(FOLDS):
        take = groups % FOLDS == k
        n = int(take.sum())
        require(n > 0, 'Missing registration fold')
        weights = np.vstack((np.ones(n), rng.multinomial(n, np.full(n, 1/n), size=draws)))
        partial = weights @ total[take].reshape(n, -1)
        fold_draws.append(partial.reshape(len(weights), *total.shape[1:]))
        sizes.append(weights @ counts[take])
    by_fold = np.stack(fold_draws)
    # Explicitly sum only the other folds to exclude even cancellation
    # noise from held-out examples.
    train = np.stack([by_fold[np.arange(FOLDS) != k, :, :-1].sum(0) for k in range(FOLDS)])
    norm = np.linalg.norm(train, axis=-1)
    require(np.all(norm > 0), 'Undefined training direction')
    projection = np.einsum('kdij,kdj->kdi', train, by_fold[:, :, -1])/norm
    pooled = projection.sum(0)/np.sum(sizes, axis=0)[:, None]
    output = {}
    for i, arm in enumerate(ARMS):
        diff = pooled[:, i]-pooled[:, 0]
        output[arm] = dict(estimate=pooled[0, i], diff=diff[0],
                           paired95=np.quantile(diff[1:], [.025, .975]).tolist(),
                           by_fold=(projection[:, 0, i]/np.array(sizes)[:, 0]).tolist())
    return output


def run(folder, arm, prepare):
    raw = (folder/f'td-{arm}.json').read_bytes()
    require(sha256(raw).hexdigest() == PINS[arm], 'Wrong decomposition')
    info = json.loads(raw)
    p = folder/f'td-{arm}.npz'
    require(sha256(p.read_bytes()).hexdigest() == info['archive'], 'Bad gradient archive')
    with np.load(p, allow_pickle=False) as f:
        ids, g = f['ids'], f['grad']
        require(list(f['lags']) == list(LAGS) and list(f['jumps']) == list(JUMPS)
                and list(f['seats']) == list(SEATS) and g.shape == (2, 430, 2, 3, 4, WIDTH)
                and len(np.unique(ids)) == 429, 'Changed gradient layout')
    original = g.sum((3, 4))
    dest = folder/f'outcome-{arm}.npz'
    if prepare:
        scores = []
        for lane in (0, 1):
            tape = data(folder/f'{arm}{lane}.npz', arm, lane)
            require(tape[-1] == info['captures'][lane] and np.array_equal(ids, tape[4]), 'Wrong E632 tape')
            phase, _ = phase_index(arm, lane, tape[2])
            scores.append(terminal(tape, phase, original[lane]))
            del tape
        with dest.open('xb') as out:
            np.savez(out, scores=np.stack(scores), source=PINS[arm])
    with np.load(dest, allow_pickle=False) as f:
        targets = f['scores']
        require(f['source'].item() == PINS[arm] and targets.shape == original.shape, 'Wrong terminal scores')
    variants = np.stack((original, g[..., :3, :].sum((3, 4)), g[:, :, :, 0].sum(3)), axis=3)
    return dict(source=PINS[arm], scores=sha256(dest.read_bytes()).hexdigest(), seats={
        name: score(np.tile(ids, 2), variants[:, :, s].reshape(-1, len(ARMS), WIDTH),
                    targets[:, :, s].reshape(-1, WIDTH)) for s, name in enumerate(SEATS)})


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folder', type=Path)
    p.add_argument('arm', choices=['a', 'b'])
    p.add_argument('--prepare', action='store_true')
    args = p.parse_args()
    print(json.dumps(run(args.folder, args.arm, args.prepare), allow_nan=False))
