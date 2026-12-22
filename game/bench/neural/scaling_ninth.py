"""E1294. Does the unchanged Scratch learning trend replicate on different deals?

From operator game/ with CUDA hidden, use scaling_ninth.py --report SHA256
--end SHA256 --outcomes SHA256 before retiring the Ascent archives. Pin the
verified training report, through-240 publication and ordered 48-file digest
independently. The earlier courses use closed development evidence only.

Every handoff policy has two measurements at the same age. Assign each course's
entire grid to one side of an odd/even split. Each side then sees all eight
handoffs, with disjoint shuffles and exactly the same four policy histories.
This measures playing strength. It cannot identify how a policy plans.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from course_trend import FIELDS, FINAL, MID, ROUNDS, SIDES, assemble, interval, panels, require, resample, slope
from scaling_extension import GAMES, fit
import scaling_halves as prior
import scored_history as history
from span_window import _bind


COURSES = (*prior.COURSES, 'ascent')
ASCENT = 'ascent.verified.json'
REACH = dict(report='eef5d2e957a5ed86527f64995515da9047e68abf401bafe8f828abac15874808',
             end='87e24e0b8799dfb0a37c1ebe71feea0f4d9cd4bc5738fa5d4d74a454a5b59726',
             outcomes='728ecb1f7619145dbf644eff6d52b3e20b135c9670e26951590e973473fd679b')
E1273 = '09388b412cd94830163f6352f41eb13c43f9e1aacb3f3591ff257d06719666d8'
PREFIX = {0: 'efc28449a32c23fed232516866367192f6d1edc7a4eb95f7c51b148336288e99',
          MID: '60df9fe86a7dee749bdf274723b5d5b0d87bfdb88767ee519ac39ecf13061718'}
ATTEMPTS = prior.ATTEMPTS | {'ascent': ('e1268', 'ae94b264b53d441b880c767c16e02c5e')}
CLOSED = history.PINS | {prior.REACH: (REACH['report'], None, REACH['end'])}
_attempt = _bind(prior._attempt, ATTEMPTS=ATTEMPTS)
_terminal = _bind(prior._terminal, REACH=ASCENT, _attempt=_attempt, PREFIX=PREFIX)


def _reader(report, end, outcomes):
    pins = (report, end, outcomes)
    require(all(isinstance(s, str) and re.fullmatch('[0-9a-f]{64}', s) for s in pins)
            and len(set(pins)) == 3, 'Expected three independent Ascent SHA-256 pins')
    scores = CLOSED | {ASCENT: (report, None, end)}
    files = history.OUTCOMES | {prior.REACH: REACH['outcomes'], ASCENT: outcomes}

    def reports(field, requested):
        stamp, _, expected = scores[field.receipt]
        require(requested == expected, 'Wrong terminal scores')
        attempt = _attempt(field)
        path = attempt/field.receipt
        trained = prior._read(path, stamp)
        proof = prior._read(field.root/f'through-{ROUNDS}.json', expected)
        prior._budget(field, trained, proof)
        if field.receipt == ASCENT:
            _terminal(field, attempt, trained, proof)
        return path, trained, proof

    return _bind(history.scores_only, PINS=scores, OUTCOMES=files, _reports=reports)


def _verify_prior(hours, data, draws):
    """Reproduce E1273 using the first 24 panels and their original training clocks."""
    prior._prior(hours, data, draws)
    result = dict(courses=prior.COURSES, opponents=FINAL, games_per_half_per_learner=prior.HALF,
                  hours=hours[:8], historical=prior.E1235, reach=REACH,
                  results={s: prior.compare(data[s][:8], draws) for s in SIDES})
    raw = json.dumps(result, sort_keys=True, allow_nan=False).encode()
    require(sha256(raw).hexdigest() == E1273, 'Eight-course baseline no longer reproduces')


def _trends(panel):
    # Odd courses supply end 1, start 3, end 3, ..., start 9.
    # Even courses supply start 2, end 2, ..., end 8. Same ages 1 through 8.
    weights = slope(range(1, 9))

    def boundaries(courses):
        return np.stack([course[:, age] for course in courses for age in (0, -1)])

    odd = np.einsum('i,ijk->jk', weights, boundaries(panel[::2])[1:-1])
    even = np.einsum('i,ijk->jk', weights, boundaries(panel[1::2]))
    # Separate all within-course changes from the redraws at fixed weights.
    # Add before resampling to retain correlations across repeated matchups.
    matched = (panel[:, :, -1]-panel[:, :, 0]).sum(0)
    redraws = (panel[1:, :, 0]-panel[:-1, :, -1]).sum(0)
    direct = panel[-1, :, -1]-panel[0, :, 0]
    require(np.allclose(matched+redraws, direct), 'Inconsistent matched and redraw paths')
    return dict(matched=matched, redraws=redraws, direct=direct,
                odd=odd, even=even, odd_minus_even=odd-even, handoffs=(odd+even)/2,
                all_nine=fit(panel), latest=panel[-1, :, -1]-panel[-1, :, 0],
                last_redraw=panel[-1, :, 0]-panel[-2, :, -1], final=panel[-1, :, -1])


def _measure(panel, draws, clocks):
    values = _trends(panel)
    cells = np.stack([v.mean(0) for v in values.values()], axis=1)
    samples = {k: weights@cells for k, weights in zip(('cell', 'family'), draws, strict=True)}
    result = {name: {k: interval(cells[:, i].mean(), x[:, i]) for k, x in samples.items()}
              for i, name in enumerate(values)}
    result['by_learner'] = {k: values[k].mean(1).tolist() for k in ('odd', 'even', 'all_nine', 'latest')}
    result['pp_per_training_gpu_hour'] = {
        k: float(values[k].mean()/h) if h is not None else None for k, h in clocks.items()}
    return result


def compare(table, draws, clocks):
    """Average siblings on the same opening before resampling full registration pairs."""
    require(table.ndim == 6 and table.shape[:3] == (9, 4, 3) and table.shape[3] > 0
            and table.shape[4:] == (2, 4) and np.isin(table, [0, 1]).all(), 'Incomplete nine-course grid')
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


def _clocks(hours):
    require(len(hours) == 9 and all(h is None or (np.isfinite(h) and h > 0) for h in hours),
            'Invalid training hours')
    # Handoffs span training on courses 2 through 8, regardless of the scoring grid.
    middle = None if None in hours[1:-1] else sum(hours[1:-1])
    return dict(odd=middle, even=middle, handoffs=middle,
                all_nine=None if None in hours else sum(hours), latest=hours[-1])


def report(archive, end, outcomes):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU analysis only')
    reader = _reader(archive, end, outcomes)
    series = [(panels.study(**{name: True}), end if name == 'ascent' else CLOSED[name+'.verified.json'][2])
              for name in COURSES]
    keys, hours, data = _bind(assemble, historical_scores=reader)(series, scores_only=True)
    draws = resample(keys, draws=8000)
    _verify_prior(hours, data, draws)
    clocks = _clocks(hours)
    return dict(courses=COURSES, opponents=FINAL, historical=E1273, hours=hours,
                games_per_course_per_learner=GAMES, training_gpu_hours_per_learner=clocks,
                ascent=dict(report=archive, end=end, outcomes=outcomes),
                results={s: compare(data[s], draws, clocks) for s in SIDES})


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--report', dest='archive', required=True)
    cli.add_argument('--end', required=True)
    cli.add_argument('--outcomes', required=True)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
