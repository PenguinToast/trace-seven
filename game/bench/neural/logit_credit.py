"""E962. Does a policy's own action preference predict incremental returns?

Run with one BLAS thread from the operator game directory. Use only the
pinned E510, E516 and E916 self-play tables. Fit on E510 binary menus.
E516 repeats the registrations on other chance streams. E916 uses later
policies and new registrations. FP32 scores approximate the BF16 draws.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from critic_innovation import PIN, interval
from paired_credit import advantage
from phase_signal import GAMES, ORDERED, SIDES, SOURCES, load, require


BONUS = .003
ROWS, USED, CENTER, MASS, OBSERVED, TD1, TD8, ACTOR, END, ENERGY, GRAD, NOISE, GG, GD, DD = range(15)
WEIGHTED_GAP, FIRST_GAP, FIRST_MASS = range(15, 18)


def binary(p, direction):
    """Score, its second moment and covariance with another centered direction.

    p is the probability of the selected action. For a binary menu the
    other direction is -p/(1-p) times that of the chosen move. At either
    deterministic limit the correction is zero.
    """
    require(p.shape == direction.shape and ((p > 0) & (p <= 1)).all(), 'Invalid binary probability')
    logit = np.zeros_like(p, dtype=float)
    live = p < 1
    logit[live] = np.log(p[live])-np.log1p(-p[live])
    centered = (1-p)*logit
    return centered, p*logit*centered, p*logit*direction


def credit(value, result):
    """Count the next same-seat voluntary decisions, then absorb at the result."""
    series = np.append(value, result)
    ids = np.arange(len(value))
    one, eight = (series[np.minimum(ids+k, len(value))]-value for k in (1, 8))
    return np.column_stack((one, eight, advantage(value, result), result-value))


def measure(rows, side, *, recent=False, wide=False):
    require(recent or not wide, 'All-menu moments require E916')
    menu = 3 if recent else 2
    a = rows[(rows[:, 1] == side) & (rows[:, menu] > 1)]
    require(len(a) and np.isfinite(a).all() and np.all(a[:, 0] == a[0, 0])
            and a[0, 4] in (-1, 1) and np.all(a[:, 4] == a[0, 4])
            and (abs(a[:, 5]) <= 1).all() and (not recent or np.all(np.diff(a[:, 2]) > 0)),
            'Invalid seat trajectory')
    # Form every target on the full seat history *before* subsetting menus.
    target = credit(a[:, 5], a[0, 4])
    actor = target[:, 2]
    direction = a[:, 6 if recent else 8]  # midpoint motion or independent sibling, never own update
    used = (a[:, menu] > 1) if wide else (a[:, menu] == 2)
    if recent:
        score, mass, cov = a[used][:, [7, 10, 9]].T
    else:
        score, mass, cov = binary(a[used, 6], direction[used])
    require((mass >= 0).all() and np.isfinite([score, mass, cov]).all(), 'Invalid menu moments')

    # Project the original gradient of the entire game. A correction on
    # binary draws must leave every other draw in that sum untouched.
    g = direction*actor
    d = np.zeros_like(g)
    d[used] = direction[used]*score-cov
    gap = target[:, 3]-actor
    return np.array([len(a), len(score), score.sum(), mass.sum(), score @ score,
                     *(score @ target[used]), actor[used] @ actor[used],
                     g.sum(), d.sum(), g @ g, g @ d, d @ d, mass @ gap[used],
                     score[0]*gap[0] if used[0] else 0., mass[0] if used[0] else 0.])


def recent(path):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == PIN, 'Changed E916 capture')
    lanes = []
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        require(tuple(data['columns']) == ('game', 'seat', 'time', 'choices', 'result', 'value',
                                           'move', 'scale', 'mm', 'ms', 'ss'), 'Wrong E916 fields')
        for index in range(4):
            rows = data[f'lane{index}']
            keys, starts = np.unique(rows[:, 0], return_index=True)
            require(np.array_equal(keys, np.arange(2, GAMES, 5)) and np.all(rows[:, 3] > 1)
                    and np.all(np.diff(rows[:, 0]) >= 0), 'Wrong recent registrations')
            lanes.append([[[measure(game, seat, recent=True, wide=wide) for seat in range(2)]
                           for game in np.split(rows, starts[1:])] for wide in (False, True)])
    return np.array(lanes).transpose(1, 0, 2, 3, 4)


def projected(lanes, draws, c):
    """Compare whole-game variance within lane, then average the four ratios.

    Before clipping, G-cD replaces the sampled c times score contribution
    by its exact expectation under the behavior menu. Matching row RMS is
    a separate diagnostic. Neither rescaling nor fitting occurs in training.
    """
    raw, matched, bounds = [], [], []
    for lane in lanes:
        g, d = lane[:, [GRAD, NOISE]].T
        old, cross, delta = (draws @ lane[:, [GG, GD, DD]]).T
        new = old-2*c*cross+c*c*delta

        def moment(x, y):
            return draws @ (x*y)-(draws @ x)*(draws @ y)/len(x)

        gg, gd, dd = moment(g, g), moment(g, d), moment(d, d)
        require(np.all(gg > 0) and np.all(dd > 0) and np.all(new > 0), 'Empty gradient direction')
        ratio = 1+(c*c*dd-2*c*gd)/gg
        raw.append(ratio)
        matched.append(ratio*old/new)
        # An optimistic descriptive bound. A separate coefficient fitted on
        # each evaluated lane cannot reduce this variance by more than R^2.
        bounds.append(gd[0]**2/(gg[0]*dd[0]))
    return dict(change_pct=interval(100*(np.mean(raw, axis=0)-1)),
                matched_pct=interval(100*(np.mean(matched, axis=0)-1)),
                in_sample_max_reduction_pct=100*np.mean(bounds))


def summarize(lanes, draws, c=None):
    pooled = (draws @ lanes.sum(axis=0)).T
    mass, actor = pooled[MASS], pooled[ACTOR]
    require(np.all(mass > 0) and np.all(pooled[ENERGY] > 0), 'No logit or actor variation')
    # Sensitivity only. A small shift in inverse temperature changes the
    # mean score by shift * menu variance to first order. Estimate one
    # shift per lane in each draw. This cannot correct arbitrary BF16 drift.
    by_lane = draws @ lanes[:, :, [MASS, CENTER, WEIGHTED_GAP, END, ACTOR]]
    weight, centered, residual, end, short = by_lane.transpose(2, 0, 1)
    gap = pooled[END]-actor
    require(np.all(weight > 0) and np.all(mass > pooled[FIRST_MASS]), 'Missing lane or later choices')
    adjusted = gap-(centered/weight*residual).sum(0)
    lane_gap = (end-short)[:, 0]
    result = dict(voluntary=int(pooled[ROWS, 0]), used=int(pooled[USED, 0]),
                  mean_centered_logit=interval(pooled[CENTER]/pooled[USED]),
                  slope={label: interval(pooled[k]/mass) for label, k in
                         [('one', TD1), ('eight', TD8), ('actor', ACTOR), ('terminal', END)]},
                  terminal_less_actor=interval(gap/mass),
                  gap_sensitivity=dict(by_lane=(lane_gap/weight[:, 0]).tolist(),
                      leave_one_lane_out=((gap[0]-lane_gap)/(mass[0]-weight[:, 0])).tolist(),
                      centered=interval(adjusted/mass),
                      omit_first=interval((gap-pooled[FIRST_GAP])/(mass-pooled[FIRST_MASS]))),
                  actor_less_entropy=interval(actor/mass-BONUS))
    if c is not None:
        gain = (2*c*actor-c*c*pooled[OBSERVED])/pooled[ENERGY]
        result.update(predicted_actor_mse_reduction_pct=interval(100*gain), **projected(lanes, draws, c))
    return result


def report(root):
    fit = load(root/'update-e510', ORDERED, measure=measure)
    coefficients = fit.sum(axis=(0, 1))
    coefficients = coefficients[:, ACTOR]/coefficients[:, MASS]
    held = load(root/'update-e510', SOURCES['cloud-curve-e398'], measure=measure)
    pair, full = recent(root/'drift-e916.npz')
    results = {}
    for name, data in [('E510_fit', fit), ('E516', held), ('E916_binary', pair), ('E916_all', full)]:
        n = 86 if name.startswith('E916') else 430
        require(data.shape == (4, n, 2, FIRST_MASS+1), 'Missing self-play lanes')
        # Same registration draw in all four streams and both seats.
        boot = np.random.default_rng(962).multinomial(n, np.full(n, 1/n), size=4000)
        draws = np.vstack([np.ones(n), boot])
        results[name] = {label: summarize(data[:, :, side], draws,
                                          None if data is fit else coefficients[side])
                         for side, label in enumerate(SIDES)}
    return results


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural')), allow_nan=False, indent=2))
