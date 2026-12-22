"""E1354. Did Scratch gains slow across ten equal-budget courses?

From operator game/ with CUDA hidden and one BLAS thread, run
scaling_tenth.py --report SHA256 --end SHA256 --outcomes SHA256 before
retiring the Summit archives. Pin summit.verified.json, through-240.json
and the ordered digest of its 48 development score files independently.

Each five-course fit uses all 15 observations per learner, retaining both
reassessments at internal boundaries at their shared age. The primary
contrast is second minus first. Negative values mean a smaller fitted rise.
Matched sums exclude reshuffles. Intervals condition on these four learners.
"""
import argparse
from hashlib import sha256
import json
from math import isfinite
import os
from pathlib import Path
import re
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from course_trend import FIELDS, FINAL, MID, ROUNDS, SIDES, assemble, interval, panels, require, resample
from scaling_extension import GAMES, fit
import scaling_halves as earlier
import scaling_ninth as ninth
import scored_history as history
from span_window import _bind


COURSES = (*ninth.COURSES, 'summit')
HALF = 5 * GAMES
ASCENT = dict(report='b987e56a25ebade41185a202be833116315fc38a333a792297c5e162bd7f8e68',
              end='7feda89611540d9831717784d5dd78ca5ec25f358c3ba586e5830ed920ce98e1',
              outcomes='4e5fa739c4dc4f5dd0695de74a416624489692c709cee25e85e8e5e13479c2d8')
E1294 = 'dc9aa3dcd521730a91fe30d7117f3bb64f14de611da013b176bf4469efe6ec88'
SUMMIT = 'summit.verified.json'
PREFIX = {0: '7f4c6866030d4d968f4b9c58bd9a0589a711081007947b16035f0fe1624798a3',
          MID: '0723bc98f3b6c20c73b25bda529aa130ae32351e4a1035c80513ef80f494d0fa'}
ATTEMPTS = ninth.ATTEMPTS | {'summit': ('e1293', '0d512518df674c38b8f286a558c5c223')}
CLOSED = ninth.CLOSED | {ninth.ASCENT: (ASCENT['report'], None, ASCENT['end'])}
OUTCOMES = history.OUTCOMES | {earlier.REACH: ninth.REACH['outcomes'], ninth.ASCENT: ASCENT['outcomes']}
_attempt = _bind(earlier._attempt, ATTEMPTS=ATTEMPTS)
_terminal = _bind(earlier._terminal, REACH=SUMMIT, _attempt=_attempt, PREFIX=PREFIX)


def _reader(summit=None):
    pins, outcomes = CLOSED, OUTCOMES
    if summit is not None:
        require(set(summit) == {'report', 'end', 'outcomes'}
                and all(isinstance(s, str) and re.fullmatch('[0-9a-f]{64}', s) for s in summit.values())
                and len(set(summit.values())) == 3, 'Expected three independent Summit SHA-256 pins')
        pins = pins | {SUMMIT: (summit['report'], None, summit['end'])}
        outcomes = outcomes | {SUMMIT: summit['outcomes']}

    def reports(field, requested):
        stamp, _, expected = pins[field.receipt]
        require(requested == expected, 'Wrong terminal scores')
        attempt = _attempt(field)
        path = attempt/field.receipt
        trained = earlier._read(path, stamp)
        proof = earlier._read(field.root/f'through-{ROUNDS}.json', expected)
        earlier._budget(field, trained, proof)
        if field.receipt == SUMMIT:
            _terminal(field, attempt, trained, proof)
        return path, trained, proof

    return _bind(history.scores_only, PINS=pins, OUTCOMES=outcomes, _reports=reports)


def _verify_prior(hours, data, draws):
    """Rebuild the E1294 publication from the first 27 panels and their original clocks."""
    ninth._verify_prior(hours, data, draws)
    clocks = ninth._clocks(hours[:9])
    result = dict(courses=ninth.COURSES, opponents=FINAL, historical=ninth.E1273, hours=hours[:9],
                  games_per_course_per_learner=GAMES, training_gpu_hours_per_learner=clocks,
                  ascent=ASCENT, results={s: ninth.compare(data[s][:9], draws, clocks) for s in SIDES})
    raw = json.dumps(result, sort_keys=True, allow_nan=False).encode()
    require(sha256(raw).hexdigest() == E1294, 'Nine-course baseline no longer reproduces')


def _assemble(summit=None):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU analysis only')
    reader = _reader(summit)
    series = [(panels.study(**{name: True}), CLOSED[name+'.verified.json'][2]) for name in ninth.COURSES]
    if summit is not None:
        series.append((panels.study(summit=True), summit['end']))
    keys, hours, data = _bind(assemble, historical_scores=reader)(series, scores_only=True)
    draws = resample(keys, draws=8000)
    _verify_prior(hours, data, draws)
    return hours, data, draws


def _clocks(hours):
    require(len(hours) == 10 and all(h is None or (type(h) in (int, float) and isfinite(h) and h > 0)
                                    for h in hours), 'Invalid training hours')

    def total(values):
        return None if None in values else sum(values)

    return dict(first_five=total(hours[:5]), next_five=total(hours[5:]), all_ten=total(hours))


def _measure(panel, draws, clocks):
    """Form each difference within learner and registration, then resample together."""
    early, late = fit(panel[:5]), fit(panel[5:])
    gains = panel[:, :, -1]-panel[:, :, 0]
    first, second = gains[:5].sum(0), gains[5:].sum(0)
    redraws = (panel[1:, :, 0]-panel[:-1, :, -1]).sum(0)
    direct = panel[-1, :, -1]-panel[0, :, 0]
    require(np.allclose(first+second+redraws, direct), 'Broken endpoint decomposition')
    values = dict(first_five=early, next_five=late, all_ten=fit(panel), fit_difference=late-early,
                  first_five_matched=first, next_five_matched=second, matched_difference=second-first,
                  all_matched=first+second, redraws=redraws, direct=direct,
                  latest=gains[-1], final=panel[-1, :, -1])
    # Rates use the full observed game span and the mean per-learner training
    # clock for that span. A restart invalidates only clocks it touches.
    denominators = dict(pp_per_100k_games=dict(first_five=HALF/100_000, next_five=HALF/100_000,
                                               all_ten=2*HALF/100_000),
                        pp_per_training_gpu_hour=clocks)
    for unit, spans in denominators.items():
        for span, cost in spans.items():
            if cost is not None:
                values[unit, span] = values[span]/cost
        if spans['first_five'] is not None and spans['next_five'] is not None:
            values[unit, 'difference'] = values[unit, 'next_five']-values[unit, 'first_five']
    cells = np.stack([v.mean(0) for v in values.values()], axis=1)
    sampled = {k: weights@cells for k, weights in zip(('cell', 'family'), draws, strict=True)}
    result = {key: {k: interval(cells[:, i].mean(), x[:, i]) for k, x in sampled.items()}
              for i, key in enumerate(values)}
    for unit, spans in denominators.items():
        result[unit] = {span: result.pop((unit, span), None) for span in (*spans, 'difference')}
    result['by_learner'] = {k: values[k].mean(1).tolist()
                            for k in ('first_five', 'next_five', 'fit_difference', 'all_ten', 'latest')}
    return result


def compare(table, draws, clocks):
    """One seat, common opponents and registration order, shared controls counted once."""
    require(table.ndim == 6 and table.shape[:3] == (10, 4, 3) and table.shape[3] > 0
            and table.shape[4:] == (2, 4) and np.isin(table, [0, 1]).all(), 'Incomplete ten-course grid')
    control = table[..., 1, :]
    require((control == control[:, :, :1]).all() and (control[:, ::2] == control[:, 1::2]).all(),
            'Changed shared reference')
    result = {}
    for name, rivals in FIELDS.items():
        net = table[..., 0, list(rivals)]
        hard = control[..., list(rivals)]
        scores = 100*net.mean(-1)
        result[name] = dict(
            raw=_measure(scores, draws, clocks),
            vs_control=_measure(scores-100*hard.mean(-1), draws, clocks),
            wins=net[-1].sum((0, 2, 3)).tolist(), games=int(net[-1, :, 0].size),
            control_wins=int(hard[-1, ::2, 0].sum()), control_games=int(hard[-1, ::2, 0].size))
    return result


def report(archive, end, outcomes):
    summit = dict(report=archive, end=end, outcomes=outcomes)
    hours, data, draws = _assemble(summit)
    clocks = _clocks(hours)
    return dict(courses=COURSES, opponents=FINAL, historical=E1294, hours=hours,
                games_per_half_per_learner=HALF, games_per_learner=2*HALF,
                training_gpu_hours_per_learner=clocks, summit=summit,
                results={s: compare(data[s], draws, clocks) for s in SIDES})


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--report', dest='archive', required=True)
    cli.add_argument('--end', required=True)
    cli.add_argument('--outcomes', required=True)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
