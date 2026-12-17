"""Post-game diagnostics and an optional temporary incentive for scoring."""

from collections import Counter
import math


def score_weight(initial, fade, offset, start=0):
    """Anneal by scheduled games, independently of the number of finished games."""
    if not 0 <= initial <= 1 or min(offset, start) < 0 or fade <= start:
        raise ValueError('Expected a weight in [0,1], a nonnegative offset and a fade after the start')
    if offset < start:
        return 0.
    return initial * max(0., (fade - offset) / (fade - start))


def add_progress(seq, final, weight, decay=.9):
    """Give the actor credit for nearby changes in the public point margin.

    The win critic, original outcomes and behavior probabilities stay intact.
    One three-point swing has unit scale. A forced prompt forwards all its
    credit to the preceding decision. No template awards credit for making a
    particular move. This deliberately changes the early training objective.
    """
    if not 0 <= weight <= 1 or not 0 <= decay <= 1:
        raise ValueError('Invalid progress incentive')
    if not weight:
        return
    sign = 1 - 2 * int(seq.rows[0][4])
    later = final[0] - final[1]
    future = 0.
    for i in reversed(range(len(seq.rows))):
        row = seq.rows[i]
        # State columns 7 and 15 are the public Corp and Runner scores.
        margin = int(row[4 + 7]) - int(row[4 + 15])
        future += sign * (later - margin) / 3.
        if row[1] > 1:
            seq.advantages[i] += weight * future
            future *= decay
        later = margin


def advantage_rms(sequences):
    """Per-seat RMS over the choices used by the actor, before PPO reuses them."""
    squares, counts = [0., 0.], [0, 0]
    for seq in sequences:
        side = int(seq.rows[0][4])
        for row, advantage in zip(seq.rows, seq.advantages, strict=True):
            if row[1] > 1:
                squares[side] += float(advantage) ** 2
                counts[side] += 1
    return {name: round(math.sqrt(squares[i] / counts[i]), 6)
            for i, name in enumerate(('corp', 'runner')) if counts[i]}


def ordinary_stats(sequences, jobs, results):
    """One record per ordinary learner seat, excluding unfinished games.

    Score the pre-action win forecast against the real outcome. Averaging
    within each game first prevents long games from dominating calibration.
    """
    totals = {side: Counter() for side in ('corp', 'runner')}
    for i, seq in sequences:
        if jobs[i].get('practice'):
            continue
        side = int(seq.rows[0][4])
        name = ('corp', 'runner')[side]
        record = totals[name]
        won = results[i]['winner'] == name
        if jobs[i][name] != 'net' or won != (seq.result == 1):
            raise ValueError('Misaligned outcome or seat')
        points = results[i]['points'][side]
        record['seats'] += 1
        record['wins'] += int(seq.result == 1)
        record['points'] += points
        record['positive'] += int(points > 0)
        record['four_plus'] += int(points >= 4)
        record['brier'] += math.fsum(((v - seq.result) * .5) ** 2 for _, v, _ in seq.behavior) / len(seq.rows)
    return {s: dict(r, brier=round(r['brier'] / r['seats'], 6)) for s, r in totals.items() if r['seats']}
