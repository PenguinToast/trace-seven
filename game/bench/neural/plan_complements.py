"""E1520. When do later choices make an otherwise unpromising setup pay?

No new play or selection. Decompose E1517/E1518 paired gains on all
scheduled deals, without conditioning on realized outcomes or turn length.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from click_sequence_score import DEALS, FOES
from response_grid import resample, _summaries


def classify(scores):
    """Does the predicted gain require combining otherwise rejected choices?"""
    q = np.asarray(scores, dtype=float)
    require(q.shape == (16,) and (np.abs(q) <= 1).all(), 'Invalid score vector')
    mask = int(q.argmax())
    root = mask & 8
    singles = [root | m for m in (4, 2, 1) if m & mask]
    if not singles:
        return 'same', root, mask
    if len(singles) == 1:
        return 'one', root, mask
    if max(q[singles]) <= q[root]:
        return 'combination', root, mask
    return 'multiple', root, mask


def held_out(two):
    # Identify combinations on two worlds. Withhold both other worlds
    # from the opening and follow-up choices. Each start contributes once.
    if two is None:
        return np.zeros(3)
    halves = np.asarray(two, dtype=float).reshape(16, 2, 2).mean(axis=2)
    result = np.zeros(3)
    for fit in range(2):
        group, root, joint = classify(halves[:, fit])
        if group == 'combination':
            gain = (halves[joint]-halves[root])/2
            result += np.array([1., gain[fit], gain[1-fit]])/2
    return result


def win(row, arm):
    return int(row[arm]['winner'] == 'runner')


def within(r):
    """All group definitions use only the forecast at the opening."""
    gain = win(r, 'joint')-win(r, 'root')
    if r['two'] is None:
        require(not gain, 'Changed fallback')
        group = 'miss'
    else:
        group, root, joint = classify(np.mean(r['two'], axis=1))
        require(root == r['choices']['root'] and joint == r['choices']['joint'], 'Changed plan')
    cover, fit, unseen = held_out(r['two'])
    return dict(group=group, gain=gain, fold_coverage=cover, fitted=fit, unseen=unseen)


def across(r):
    """Does the second turn rescue a change to the first turn?

    Base and release both use ordinary second turns. Fixed and both
    optimize the follow-up separately for each of those two first turns.
    """
    revised = r['choices']['release'] != r['choices']['base']
    original = win(r, 'fixed')-win(r, 'base')
    revised_gain = win(r, 'both')-win(r, 'release')
    revision = win(r, 'release')-win(r, 'base')
    net = win(r, 'both')-win(r, 'fixed')
    interaction = revised_gain-original
    require(net == revision+interaction and (revised or not (net or revision or interaction)),
            'Inconsistent turn pairing')
    return dict(group='revised' if revised else 'retained', gain=net, revision=revision,
                interaction=interaction, fixed_follow=original, joint_follow=revised_gain)


def panel(rows, keys, draws):
    n = len(rows)
    outcomes = np.asarray([r['gain'] for r in rows])
    effects, counts = {}, {}
    for group in sorted({r['group'] for r in rows}):
        mask = np.asarray([r['group'] == group for r in rows])
        v = outcomes*mask
        counts[group] = dict(starts=int(mask.sum()), wins_added=int((v > 0).sum()),
                             wins_lost=int((v < 0).sum()))
        effects['gain_'+group] = v
    require(np.array_equal(sum(effects.values()), outcomes), 'Unassigned change')
    effects.update({k: np.asarray([r[k] for r in rows]) for k in rows[0] if k != 'group'})
    values = {k: x.reshape(DEALS, -1).mean(axis=1) for k, x in effects.items()}
    estimates = _summaries(keys, draws, values)
    for effect in estimates.values():
        del effect['leave_one_family_pp']
    return dict(games=n, counts=counts, effects=estimates)


def report(rows, stage):
    from turn_robust import families
    if stage == 1:
        from click_sequence_score import check
        analyse = within
    else:
        from two_round_score import check
        analyse = across
    rows = sorted(rows, key=lambda r: (r['index'], r['grid'], FOES.index(r['corp'])))
    require([(r['index'], r['grid'], r['corp']) for r in rows] ==
            [(i, g, c) for i in range(DEALS) for g in 'ab' for c in FOES], 'Changed panel')
    for r in rows:
        check(r)
    keys = families()
    draws = resample(keys, draws=10000)
    return {label: panel([analyse(r) for r in rows if r['corp'] in rivals], keys, draws)
            for label, rivals in [('transfer', FOES[:2]), ('hard', FOES[2:])]}


if __name__ == '__main__':
    cli = argparse.ArgumentParser()
    cli.add_argument('stage', type=int, choices=(1, 2))
    stage = cli.parse_args().stage
    if stage == 1:
        from click_sequence import read
    else:
        from two_round_choice import read
    print(json.dumps(report(read(), stage), sort_keys=True, allow_nan=False))
