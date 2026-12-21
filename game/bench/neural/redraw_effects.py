"""E1159. Which changes in playing strength recur when opening hands change?

Run with the E1155 report SHA-256. E1151 was already seen. The pooled
intervals are descriptive, conditional on these same four trained learners.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cache_strength import FIELDS, FINAL, SIDES, align, resample
from circuit_rule import LANES, ROUNDS, require
import pooled_growth
import redraw

ZERO = '64675cc608ada25610d0909387b97fe27041abd5821a590ade02aa6dc54e1d98'


def statistics(earlier, later, draws):
    """Each row is one physical pair, averaged over both sibling pairs."""
    x, y = np.asarray(earlier, float), np.asarray(later, float)
    require(x.shape == y.shape and x.ndim == 1 and np.isfinite((x, y)).all(), 'Unmatched pairs')
    cells, families = draws

    def interval(values):
        return np.quantile(values, [.025, .975]).tolist()

    def fit(a, b, weights):
        # Predict the fresh change using the *original* change at the same pair.
        # Center each bootstrap replicate using its own resampling weights.
        ma, mb = weights @ a, weights @ b
        variance = weights @ (a*a) - ma*ma
        require(np.min(variance) > 0, 'No replay variation')
        return (weights @ (a*b)-ma*mb)/variance

    mean = (x+y)/2
    slope = fit(x, y, np.full(len(x), 1./len(x)))
    return dict(original_pp=float(x.mean()), fresh_pp=float(y.mean()), pooled_pp=float(mean.mean()),
                pooled95=interval(cells @ mean), crossed95=interval(families @ mean),
                fresh_minus_original95=interval(cells @ (y-x)), slope=float(slope),
                slope95=interval(fit(x, y, cells)), crossed_slope95=interval(fit(x, y, families)))


def combine(first, second, draws):
    # [learner, age, deck pair, player or control, rival].
    require(first.shape == second.shape == (4, 2, 144, 2, 4)
            and tuple(FINAL) == ('hard', 'medium', 'guarded', 'past'), 'Changed trial layout')
    fields = {}
    for name, rivals in FIELDS.items():
        if name == 'scripted':
            continue
        panels = []
        wins = []
        for table in (first, second):
            require(np.isin(table, (0, 1)).all() and np.array_equal(table[::2, :, :, 1], table[1::2, :, :, 1])
                    and np.array_equal(table[:, 0, :, 1], table[:, 1, :, 1]), 'Different controls')
            score = table[:, :, :, 0, :][..., list(rivals)].astype(float)
            wins.append(score.sum((0, 2, 3)).astype(int).tolist())
            panels.append(100*(score[:, 1]-score[:, 0]).mean((0, 2)))
        fields[name] = panels
        yield name, dict(wins=wins, **statistics(*panels, draws))
    gap = [h-t for h, t in zip(fields['hard'], fields['transfer'], strict=True)]
    yield 'hard_minus_transfer', statistics(*gap, draws)


def run(pin):
    original = redraw.panels.study(sweep=True)
    fresh = redraw.panels.study(sustain=True)
    saved = redraw.pinned(redraw.ROOT/'report.json', pin)
    report, second = redraw.run(fresh, ZERO, False, with_rows=True)
    require(saved == json.loads(json.dumps(report, allow_nan=False)), 'Changed redraw result')
    _, first = pooled_growth.read(original, ROUNDS, redraw.SWEEP)
    for old, new in zip(original.rule.SEEDS, fresh.rule.SEEDS, strict=True):
        for lane in LANES:
            require(all(first[old][lane, i]['sha'] == second[new][lane, i]['sha'] for i in (0, ROUNDS)),
                    'Different trained policies')
    keys, a = align(first, [0, ROUNDS])
    other, b = align(second, [0, ROUNDS])
    require(keys == other, 'Different physical matchups')
    draws = resample(keys, draws=8000)
    return dict(original=redraw.SWEEP, redraw=pin,
                results={seat: dict(combine(a[seat], b[seat], draws)) for seat in SIDES})


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('redraw')
    print(json.dumps(run(cli.parse_args().redraw), allow_nan=False, sort_keys=True))
