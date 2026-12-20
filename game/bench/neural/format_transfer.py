"""E858. Does increasing the share of Standard games change the direction of learning?

Run from game/ with CPU NumPy, one BLAS thread and CUDA hidden:
python -IB bench/neural/format_transfer.py .neural/td-e632

Treat E635's main-action terminal projection as the outcome measure.
The secondary measure is alignment with .8 GAE on the same held-out
matchups. Neither projection estimates win percentage points.
"""
import argparse
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
import opening_tapes
from step_fit import FOLDS, WIDTH, partition
from terminal_direction import PINS, SEATS


REPORTS = {
    'a': '433a0b8ebae791b4fecfae1ae3dd64fe81d9b2244aefc4705cba87e9723cbc97',
    'b': '9ff30c225338296578510d7368d88d6bbacf338c306d7dae930124f981d9f900',
}
FITS = ('ordinary', 'balanced', 'standard', 'open')
TESTS = ('all', 'standard', 'open')
SIGNALS = ('gae', 'terminal')
DRAWS, SEED = 4000, 858


def read(folder, arm):
    """Bind each table to the original actors, registrations and E635 scores."""
    raw = (folder/f'td-{arm}.json').read_bytes()
    report = (folder/f'direction-{arm}.json').read_bytes()
    require(digest(raw) == PINS[arm] and digest(report) == REPORTS[arm], 'Changed E632/E635 reports')
    info, ref = json.loads(raw), json.loads(report)
    archive = (folder/f'td-{arm}.npz').read_bytes()
    outcome = (folder/f'outcome-{arm}.npz').read_bytes()
    require(digest(archive) == info['archive'] and digest(outcome) == ref['scores']
            and ref['source'] == PINS[arm], 'Changed gradient tables')
    with np.load(BytesIO(archive), allow_pickle=False) as td, np.load(BytesIO(outcome), allow_pickle=False) as z:
        ids, gae, scores = td['ids'], td['grad'].sum((3, 4)), z['scores']
        require(z['source'].item() == PINS[arm] and tuple(td['seats']) == SEATS
                and gae.shape == scores.shape == (2, 430, 2, WIDTH) and len(np.unique(ids)) == 429,
                'Changed score layout')
    for lane in (0, 1):
        path, ordinary = opening_tapes.load(arm, lane)
        pairs = json.loads(path.read_bytes())['pairs'][:430]
        require(info['proof'][lane]['marker'] == opening_tapes.MARKERS[arm, lane]
                and ordinary == tuple(range(430)) and np.array_equal(ids, partition(pairs))
                and all(d['format'] == ('standard' if i < 161 else 'open')
                        for i, pair in enumerate(pairs) for d in pair), 'Changed registrations')
    return ids, gae, scores, ref['seats']


def resample(ids, draws):
    """One draw per distinct matchup. Repeated slots in either format stay together."""
    groups, index = np.unique(ids, return_inverse=True)
    rng = np.random.default_rng(SEED)
    weights = np.ones((draws+1, len(groups)))
    for fold in range(FOLDS):
        take = groups % FOLDS == fold
        n = int(take.sum())
        require(n > 0, 'Missing registration fold')
        weights[1:, take] = rng.multinomial(n, np.full(n, 1/n), size=draws)
    return weights[:, index]


def projections(ids, standard, gae, terminal, weights):
    """Refit each unit direction on the four other folds, separately for every draw.

    Inputs have one vector per lane and slot. The result is indexed by
    bootstrap draw (point estimate at zero), fit, test format and signal.
    """
    require(gae.shape == terminal.shape and gae.ndim == 3 and gae.shape[1] == len(ids)
            and standard.shape == ids.shape and standard.dtype == np.bool_
            and weights.shape[1] == len(ids) and np.isfinite(gae).all() and np.isfinite(terminal).all(),
            'Inconsistent scoring populations')
    lanes, slots, width = gae.shape
    # Aggregate both lanes once, keeping their paired contribution per registration.
    vectors = np.column_stack((gae.sum(0), terminal.sum(0), np.full(slots, lanes)))
    partitions = [[(ids % FOLDS == k) & fmt for fmt in (standard, ~standard)] for k in range(FOLDS)]
    result = np.empty((len(weights), len(FITS), len(TESTS), len(SIGNALS)))
    for start in range(0, len(weights), 128):
        w = weights[start:start+128]
        totals = np.stack([np.stack([w[:, take] @ vectors[take] for take in pair], axis=1)
                           for pair in partitions])
        # Sum over training folds only. Even the balancing counts exclude the test fold.
        projected = np.zeros((len(w), len(FITS), 2, len(SIGNALS)))
        for k, held in enumerate(totals):
            fit = totals[np.arange(FOLDS) != k].sum(0)
            x, n = fit[:, :, :width], fit[:, :, -1:]
            require((n > 0).all(), 'Missing training format')
            # Equal total weight per format, before normalizing the combined vector.
            directions = np.stack((x.sum(1), (x/n).sum(1), x[:, 0], x[:, 1]), axis=1)
            norm = np.linalg.norm(directions, axis=-1, keepdims=True)
            require((norm > 0).all(), 'Undefined training direction')
            test = held[:, :, :-1].reshape(len(w), 2, len(SIGNALS), width)
            projected += np.einsum('dfi,dtsi->dfts', directions/norm, test)
        count = totals[..., -1].sum(0)
        require((count > 0).all(), 'Missing test format')
        result[start:start+len(w), :, 0] = projected.sum(2)/count.sum(1)[:, None, None]
        result[start:start+len(w), :, 1:] = projected/count[:, None, :, None]
    return result


def summarize(values):
    """Paired contrasts use the same resampled registrations through fitting and scoring."""
    def interval(x):
        return dict(estimate=float(x[0]), paired95=np.quantile(x[1:], [.025, .975]).tolist())

    def contrast(x):
        estimates = dict(zip(FITS, x[0].tolist(), strict=True))
        differences = {name: interval(x[:, i]-x[:, 0]) for i, name in enumerate(FITS) if i}
        return dict(projections=estimates, minus_ordinary=differences,
                    standard_minus_open=interval(x[:, 2]-x[:, 3]))

    return {name: {split: contrast(values[:, :, t, s]) for t, split in enumerate(TESTS)}
            for s, name in enumerate(SIGNALS)}


def run(folder):
    reference = None
    parents = {}
    for arm in REPORTS:
        ids, gae, scores, expected = read(folder, arm)
        if reference is None:
            reference = ids
            weights = resample(ids, DRAWS)
        require(np.array_equal(ids, reference), 'Different matchup order across parents')
        parents[arm] = {}
        for s, seat in enumerate(SEATS):
            values = projections(ids, np.arange(len(ids)) < 161, gae[:, :, s], scores[:, :, s], weights)
            require(abs(values[0, 0, 0, 1] - expected[seat]['gae']['estimate']) < 1e-10,
                    'E635 projection failed to reproduce')
            parents[arm][seat] = values
    parents['mean'] = {seat: (parents['a'][seat]+parents['b'][seat])/2 for seat in SEATS}
    return dict(draws=DRAWS, seed=SEED, reports=REPORTS, matchup_groups=len(np.unique(reference)),
                games_per_parent=dict(standard=322, open=538), results={
                    arm: {seat: summarize(v) for seat, v in seats.items()} for arm, seats in parents.items()})


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    print(json.dumps(run(cli.parse_args().folder), allow_nan=False))
