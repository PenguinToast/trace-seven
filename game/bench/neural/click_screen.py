"""E1272. Can the unaided opening representation predict order after matching counts?

From operator game/ with CUDA hidden and one BLAS thread run
click_screen.py CAPTURE SHA256. No winner or future feature is an input.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from click_order import labels, windows
from plan_actions_score import ridge


def split(events, rows, held, rng):
    # Split registered pairs before forming any strata. The same pair
    # stays on one side for every seat history and every learner.
    part = events[(events[:, 1] % 3 == 0) == held]
    first, y, receipt = labels(part)
    where = np.searchsorted(rows, first)
    require(np.array_equal(rows[where], first), 'Wrong first main rows')
    _, groups = windows(part)
    perm = np.arange(len(y))
    for ids in groups.values():
        perm[ids] = rng.permutation(ids)
    return where, y.astype(float), perm, receipt


def forecast(x, train, held, y, shuffled):
    # Use the same ridge penalty as E1262. Fit both heads in one solve.
    # No auxiliary class, game or count inputs are available to the fit.
    center = x[train].mean(0)
    coeff = ridge(x[train]-center, np.column_stack((y, y[shuffled])))
    return np.split((x[held]-center) @ coeff, 2, axis=1)


def incremental(mean, centered, train, held, y, shuffled):
    """After the initial screen, keep the mean-only fit exactly fixed.

    A second ridge map learns just the remaining error from the chosen
    move relative to the menu. Use the same penalty rule for both maps.
    """
    m = mean-mean[train].mean(0)
    c = centered-centered[train].mean(0)
    outcomes = np.column_stack((y, y[shuffled]))
    base = ridge(m[train], outcomes)
    if not c[train].any():
        return np.split(m[held] @ base, 2, axis=1)
    extra = ridge(c[train], outcomes-m[train] @ base)
    return np.split(m[held] @ base + c[held] @ extra, 2, axis=1)


def score(events, roots, selected, mean, slot):
    ids, _ = windows(events)
    require(len(ids) > 0 and np.array_equal(events[ids, 0], roots) and (events[:, 1] < 430).all()
            and selected.shape == mean.shape == (len(ids), 384)
            and all(x.dtype == np.float32 and np.isfinite(x).all() for x in (selected, mean)),
            'Invalid E1272 capture')
    _, _, full = labels(events)
    rng = np.random.default_rng(1272+slot)
    train, y, perm, fit = split(events, roots, False, rng)
    held, test, _, check = split(events, roots, True, rng)
    require(len(train) and len(held) and len(train)+len(held) == len(ids)
            and not np.intersect1d(train, held).size, 'Wrong split')
    baseline = float(np.sum(test**2))
    predictions = {}
    # A centered selected action can distinguish two choices without
    # directly encoding what the average move at that opening looks like.
    for key, x in [('selected', selected), ('mean', mean), ('centered', selected-mean)]:
        for layer, block in zip(('readout', 'policy'), np.split(x, 2, axis=1), strict=True):
            actual, random = forecast(block.astype(float), train, held, y, perm)
            predictions[layer+'_'+key] = dict(
                error=float(np.sum((test-actual)**2)), permuted=float(np.sum((test-random)**2)))
    for layer, a, b in zip(('readout', 'policy'), np.split(mean, 2, axis=1),
                           np.split(selected-mean, 2, axis=1), strict=True):
        actual, random = incremental(a.astype(float), b.astype(float), train, held, y, perm)
        predictions[layer+'_incremental'] = dict(
            error=float(np.sum((test-actual)**2)), permuted=float(np.sum((test-random)**2)))
    return dict(full=full, fit=fit, check=check, zero=baseline, predictions=predictions)


def report(path, pin):
    from turn_capture import PIN, source
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and os.environ.get('OPENBLAS_NUM_THREADS') == '1',
            'Use one CPU BLAS thread')
    raw = regular(path).read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Different capture')
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        require(data['archive'].item() == PIN and data['registration'].item() == source.PAIRS,
                'Wrong E1168 source')
        slots = [score(*(data[k+str(i)] for k in ('events', 'roots', 'selected', 'mean')), i)
                 for i in range(4)]
    zero = sum(item['zero'] for item in slots)
    require(zero > 0, 'No measurable residual order')
    pooled = {}
    for key in slots[0]['predictions']:
        errors = [item['predictions'][key] for item in slots]
        pooled[key] = dict(gain=1-sum(e['error'] for e in errors)/zero,
                           vs_permuted=sum(e['permuted']-e['error'] for e in errors)/zero,
                           by_slot=[1-e['error']/s['zero'] for e,s in zip(errors, slots, strict=True)])
    return dict(capture=pin, archive=PIN, primary='policy_centered', slots=slots, pooled=pooled)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('path', type=Path)
    cli.add_argument('pin')
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
