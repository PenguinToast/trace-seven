"""E603. How far does a single PPO update move a whole seat's play?

From game/ with one BLAS thread, run
python -IB bench/neural/seat_shift.py .neural/update-e510

Only the chosen seat changes, to a per-decision probability mixture of the
parent and the separately fitted sibling. Stop changing it at a specified
voluntary decision count, then use the parent to the end. Keep short games.
The training sampler used BF16, float log-softmax and 24-bit draws. These
FP32 policy replays cannot recover the exact behavior probabilities.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from phase_signal import GAMES, ORDERED, SIDES, SOURCES, load
from update_transfer import FIELDS


SEED, DRAWS = 603, 4000
LIMITS = (32, 128, None)
MIX = (.5, 1.)
N, WIN, KL, W, W2, RAW, CONTROLLED, METRICS = range(8)
OTHER, DIVERGENCE = (FIELDS.index(k) for k in ('other', 'kl_other'))


def path(log_ratio, forecast, win, mix):
    """Return prefix weights and cumulative win changes on one voluntary history.

    With exact probabilities, E[W_t-W_{t-1} | history before choice t] = 0.
    Consequently subtracting a fixed pre-action forecast from the terminal
    indicator in each increment leaves the expectation unchanged. This does
    not require the forecast to be a well-calibrated critic.
    """
    require(0 <= mix <= 1 and win in (0, 1) and log_ratio.ndim == 1 and log_ratio.size
            and forecast.shape == log_ratio.shape and np.isfinite(log_ratio).all()
            and np.all((0 <= forecast) & (forecast <= 1)), 'Invalid seat history')
    with np.errstate(over='raise', invalid='raise', divide='raise'):
        delta = mix*np.expm1(log_ratio)
        weights = np.exp(np.cumsum(np.log1p(delta)))
        increments = np.r_[1., weights[:-1]] * delta
        require((weights > 0).all() and np.isfinite(weights).all()
                and np.allclose(np.cumsum(increments), weights-1, rtol=1e-10, atol=1e-11),
                'Invalid trajectory weights')
        return weights, np.cumsum(increments * (win-forecast))


def game(rows, side):
    """Use the child's centered change minus its full-menu KL to undo centering."""
    require(rows.ndim == 2 and rows.shape[1] == len(FIELDS) and len(rows)
            and np.isfinite(rows).all() and (rows[:, 0] == rows[0, 0]).all()
            and side in (0, 1) and ((rows[:, 1] == 0) | (rows[:, 1] == 1)).all()
            and np.all((rows[:, 2] >= 1) & (rows[:, 2] == np.floor(rows[:, 2]))),
            'Invalid game rows')
    result = rows[:, 4]*(1-2*rows[:, 1])
    require(result[0] in (-1, 1) and (result == result[0]).all(), 'Inconsistent winner')
    seat = rows[rows[:, 1] == side]
    forced = seat[seat[:, 2] == 1]
    require((forced[:, 6] == 1).all() and (forced[:, 7:] == 0).all(), 'Nontrivial forced action')
    active = seat[seat[:, 2] > 1]
    p, kl = active[:, 6], active[:, DIVERGENCE]
    ratio = active[:, OTHER]-kl
    q = p*np.exp(ratio)
    require(len(active) and (kl >= -1e-12).all()
            and ((p > 0) & (p < 1) & (q > 0) & (q < 1)).all(), 'Invalid policy mass or KL')
    # Merging all other options gives a lower bound on the saved KL.
    # For binary menus it reconstructs the complete divergence.
    merged = -p*ratio - (1-p)*(np.log1p(-q)-np.log1p(-p))
    binary = active[:, 2] == 2
    require((merged <= kl+1e-11).all() and np.allclose(merged[binary], kl[binary], atol=1e-11, rtol=1e-8),
            'Inconsistent reconstructed divergence')
    win = (active[0, 4]+1)/2
    forecast = (active[:, 5]+1)/2
    lengths = np.array([min(len(active), k) if k else len(active) for k in LIMITS])
    at = lengths-1
    # Only full sibling KL is available. Chosen probabilities alone cannot
    # reconstruct the probability-mixture KL on larger menus.
    cumulative = kl.cumsum()[at]
    arms = []
    for mix in MIX:
        weights, change = path(ratio, forecast, win, mix)
        w = weights[at]
        arms.append(np.column_stack((lengths, np.full_like(w, win), cumulative,
                                     w, w*w, (w-1)*win, change[at])))
    return np.stack(arms)


def interval(values):
    return dict(mean=values[0], paired95=np.quantile(values[1:], [.025, .975]).tolist())


def summarize(lanes, draws):
    """Cluster the same registration index across seats, lanes and interventions."""
    size, games = lanes.shape[:2]
    require(lanes.shape == (size, games, 2, len(MIX), len(LIMITS), METRICS)
            and draws.shape[1] == games and (draws[0] == 1).all()
            and (draws >= 0).all() and (draws.sum(1) == games).all(), 'Invalid resample')
    # Sum moments before forming the ESS ratio. Averaging lane weights first
    # and then squaring would substantially overstate the effective support.
    total = lanes.sum(0)
    s = (draws @ total.reshape(games, -1)).reshape(len(draws), *total.shape[1:])/(size*games)
    result = dict(games=size*games)
    for side, name in enumerate(SIDES):
        result[name] = dict(parent_win_pct=interval(100*s[:, side, 0, 0, WIN]))
        for j, limit in enumerate(LIMITS):
            base = s[:, side, 0, j]
            out = dict(voluntary=int(total[:, side, 0, j, N].sum()),
                       mean_moves=interval(base[:, N]), full_sibling_kl_per_game=interval(base[:, KL]),
                       full_sibling_kl_per_move=interval(base[:, KL]/base[:, N]))
            for i, alpha in enumerate(MIX):
                x = s[:, side, i, j]
                out[str(alpha)] = dict(
                    mean_weight=interval(x[:, W]), max_weight=lanes[:, :, side, i, j, W].max(),
                    ess_pct=interval(100*x[:, W]**2/x[:, W2]),
                    raw_pp=interval(100*x[:, RAW]), controlled_pp=interval(100*x[:, CONTROLLED]),
                    normalized_pp=interval(100*((x[:, RAW]+x[:, WIN])/x[:, W]-x[:, WIN])))
            full, half = s[:, side, 1, j], s[:, side, 0, j]
            out['full_minus_half_pp'] = interval(100*(full[:, CONTROLLED]-half[:, CONTROLLED]))
            result[name][str(limit) if limit else 'whole'] = out
    return result


def report(folder):
    # phase_signal.load pins the score bytes, training archive and schema,
    # checks the stride and restores within-game order with a stable sort.
    data = dict(E510=load(folder, ORDERED, measure=game),
                E516=load(folder, SOURCES['cloud-curve-e398'], measure=game))
    data['pooled'] = np.concatenate(list(data.values()))
    require(tuple(data['pooled'][:, :, :, 0, -1, N].sum((0, 1))) == (343538, 843031),
            'Wrong voluntary coverage')
    counts = np.random.default_rng(SEED).multinomial(GAMES, np.full(GAMES, 1/GAMES), size=DRAWS)
    draws = np.vstack((np.ones(GAMES), counts))
    return dict(seed=SEED, draws=DRAWS, registration_indices=GAMES,
                cohorts={key: summarize(value, draws) for key, value in data.items()},
                note='Approximate change against the unchanged parent on training openings only. '
                     'Each seat separately mixes in the sibling on the first 32, 128 or all voluntary '
                     'choices. FP32 replay of BF16 behavior. Intervals condition on fitted policies. '
                     'A non-unit mean weight warns of finite sample or replay error. '
                     'ESS describes weight concentration, not independent game count.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False, indent=2))
