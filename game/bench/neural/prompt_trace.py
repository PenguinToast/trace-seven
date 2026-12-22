"""E1280. Does redistributing trace decay between main and other choices improve forecasts?

Run prompt_trace.py .neural on the pinned E1216 continuations. No fitting
to their outcomes. The two rates come from the E1279 self-play menu counts.
"""
import argparse
import json
import math
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from span_window import _bind
import turn_credit_study as earlier
from turn_credit_study import require


# Preserve the sum of log attenuation over E1279 adjacent Runner openings.
# Both endpoints are main, so the counts agree for either edge convention.
MAIN, OTHER = 98_744, 381_531
BASE, PROMPT = .8, .95
CLICK = math.exp((math.log(BASE)*(MAIN+OTHER) - math.log(PROMPT)*OTHER)/MAIN)
NAMES = ('ordinary', 'incoming', 'outgoing')


def forecast(tape, outcome):
    """Targets at a main root. Tape starts with the next voluntary estimate."""
    require(outcome in (-1, 1), 'Missing terminal outcome')
    ordinary = incoming = outgoing = float(outcome)
    for i in reversed(range(len(tape))):
        _, main, value = tape[i]
        require(type(main) is bool and -1 <= value <= 1, 'Unexpected future estimate')
        before = i == 0 or tape[i-1][1]
        ordinary = value + BASE*(ordinary-value)
        incoming = value + (CLICK if main else PROMPT)*(incoming-value)
        outgoing = value + (CLICK if before else PROMPT)*(outgoing-value)
    return ordinary, incoming, outgoing


def group(rows):
    # Keep the original eligibility, clocks, denominator and cross-draw scores.
    standard, z, _, lag, ended = earlier.forecasts(rows)
    scores = np.zeros((*z.shape, len(NAMES)))
    for i, trio in enumerate(rows):
        for k, entry in enumerate(trio):
            moves = entry['root']['moves']
            require(len(moves) == len(set(moves)) == 2, 'Expected sampled and alternative moves')
            for role, move in enumerate(moves):
                key = str(move)
                actor = entry['actual'][key]['winner']
                require(actor in ('corp', 'runner'), 'Missing winner')
                targets = forecast(entry['tapes'][key], 1 if actor == 'runner' else -1)
                scores[i, k] += (role-.5)*np.asarray(targets)
    require(np.array_equal(scores[:, :, 0], standard[:, :, 0]), 'Changed E1216 comparison')
    terms = {name: earlier.terms(scores[:, :, i], z) for i, name in enumerate(NAMES)}
    values = {name+'_'+label: a[:, j] for name, a in terms.items() for j, label in enumerate(earlier.COLS)}
    for new, old in (('incoming', 'ordinary'), ('outgoing', 'ordinary'), ('incoming', 'outgoing')):
        gap = terms[new]-terms[old]
        require(np.allclose(gap[:, 0], gap[:, 1]+gap[:, 2]), 'Invalid error decomposition')
        for j, label in enumerate(earlier.COLS[:3]):
            values[f'{new}_vs_{old}_{label}'] = gap[:, j]
    return {k: np.r_[v.sum(), v.sum()-v] for k, v in values.items()}, lag, ended


_slices = _bind(earlier.report, group=group)


def report(directory):
    result = _slices(directory)
    total = result['panels']['all']
    require(total['games'] == 864 and total['roots'] == 817, 'Wrong development sample')
    result['trace'] = dict(main=CLICK, other=PROMPT, ordinary=BASE, counts=[MAIN, OTHER])
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    print(json.dumps(report(cli.parse_args().directory), sort_keys=True, allow_nan=False))
