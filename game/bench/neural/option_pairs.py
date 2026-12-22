"""E1307. Compare paired Runner field games, including every outcome.

The caller verifies the common registration schedule, simulator receipts
and frozen actors. The traces establish where actual choices first differ.
A recorded code shows what was executed. Independence of its draw comes
from the field implementation and cannot be inferred from the trace.
"""
from itertools import accumulate
import re

from checkpoint_window import require


def _schedule(game, hold):
    """Validate each two-turn window and index the voluntary Runner mains."""
    tape = game['trace']
    require(game['winner'] in ('corp', 'runner') and re.fullmatch('[0-9a-f]{64}', game['digest'])
            and type(game['steps']) is int and game['steps'] >= len(tape) > 0
            and all(type(x) is int and x >= 0 for x in tape), 'Invalid game trace')
    result = {}
    previous, last_turn, anchor = -1, 0, None
    opening = last_code = None
    for offset, action, turn, plan, code, first in game['mains']:
        require(all(type(x) is int for x in (offset, action, turn, plan, code))
                and previous < offset < len(tape) and action == tape[offset]
                and turn >= max(1, last_turn) and 0 <= plan < 4 and 0 <= code < 4,
                'Invalid main or trace offset')
        require(first is (anchor is None or turn >= anchor+2), 'Invalid plan boundary')
        if first:
            anchor, opening = turn, plan
        require(plan == opening, 'Opening plan changed within window')
        if turn == anchor or hold:
            require(code == opening, 'Wrong held code')
        elif turn == last_turn:
            require(code == last_code, 'Redrew within second turn')
        stage = 'first' if first else 'later' if turn == anchor else 'next'
        result[offset] = turn, stage, plan, code
        previous, last_turn, last_code = offset, turn, code
    return result


def _divergence(a, b, redraw):
    left, right = _schedule(a, redraw), _schedule(b, False)
    x, y = a['trace'], b['trace']
    offset = next((i for i, (p, q) in enumerate(zip(x, y)) if p != q), None)
    if offset is None:
        require(len(x) == len(y), 'One action tape ends before divergence')
        require(all(a[key] == b[key] for key in ('winner', 'digest', 'steps')),
                'Same actions with different terminal evidence')

    # The menus must align up to and including the first changed move.
    # Later histories can differ arbitrarily, even in their number of turns.
    for i in left.keys() | right.keys():
        if offset is not None and i > offset:
            continue
        require(i in left and i in right and left[i][:2] == right[i][:2],
                'Unpaired main or turn in common history')
        if redraw:
            require(left[i][2] == right[i][2], 'Redraw changed the opening plan')

    if offset is None:
        return 'unchanged'
    if offset not in left:
        return 'anomalous'
    _, stage, _, code = left[offset]
    if redraw and (stage != 'next' or code == right[offset][3]):
        return 'anomalous'
    return stage


def _paired95(n, positive, negative):
    """Percentile bootstrap of the paired win-rate difference, in points.

    One resampled game has net Runner wins -1, 0 or 1. Convolve its
    empirical law n times to avoid sampling noise in the two quantiles.
    Keep integer counts of resamples. At the end, mass[j] counts the
    resamples yielding j - n net wins, out of n**n ordered resamples.
    """
    loss, tie, win = negative, n-positive-negative, positive
    mass = [1]
    for _ in range(n):
        padded = [0, 0, *mass, 0, 0]
        mass = [loss*padded[i+2] + tie*padded[i+1] + win*padded[i] for i in range(len(mass)+2)]
    cdf = list(accumulate(mass))
    limits = [next(i for i, count in enumerate(cdf) if 40*count >= q*cdf[-1]) for q in (1, 39)]
    return [100*(i-n)/n for i in limits]


def compare(a, b, redraw=False):
    """A minus B over all paired deals. For redraw use A=Hold, B=Redraw.

    Anomalies are zero-based deal indices. They count in the effect and
    interval, but their first action difference lacks a clean attribution
    to the intended intervention. The interval conditions on these fits.
    """
    n = len(a)
    require(n and n == len(b), 'Expected nonempty paired games')
    counts = dict(first=0, later=0, next=0, unchanged=0, anomalous=0)
    anomalies = []
    a_wins = b_wins = a_only = b_only = 0
    for i, (left, right) in enumerate(zip(a, b, strict=True)):
        stage = _divergence(left, right, redraw)
        counts[stage] += 1
        if stage == 'anomalous':
            anomalies.append(i)
        x, y = left['winner'] == 'runner', right['winner'] == 'runner'
        a_wins += x
        b_wins += y
        a_only += x and not y
        b_only += y and not x
    return dict(games=n, a_wins=a_wins, b_wins=b_wins, a_only=a_only, b_only=b_only,
                pp=100*(a_only-b_only)/n, paired95_pp=_paired95(n, a_only, b_only),
                **counts, anomalous_indices=anomalies)
