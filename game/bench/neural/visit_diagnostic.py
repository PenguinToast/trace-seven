"""Test truncated same-seat visitation weights on held-out Scratch updates.

From game/ with one BLAS thread, run
python -IB bench/neural/visit_diagnostic.py .neural/update-e510
Only the authenticated E510/E516 score files are read. No game or training.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_transfer as score
from credit_risk import TABLES, estimate
from dual_report import require
from seat_shift import DIVERGENCE, OTHER, path
from update_transfer import PARENT


SEED = 1608
CONFIGS = {'block16': (16, 2.), 'tight': (16, 1.25), 'uncapped': (16, None),
           'block8': (8, 2.), 'block32': (32, 2.)}
N, OBS, BLOCKS, SINGLE, PREFIX, CAPPED, WEIGHT, SQUARE, SHIFT, KL, TERMINAL, LINEAR, RAW, CLIPPED = range(14)


def earlier(log_ratios, length):
    """Exclusive product since this seat's block start. Singletons occupy a row."""
    x = np.asarray(log_ratios, float)
    require(x.ndim == 1 and len(x) and np.isfinite(x).all()
            and type(length) is int and length >= 1, 'Invalid seat history')
    blocks = np.zeros((len(x)+length-1)//length*length)
    blocks[1:len(x)] = x[:-1]
    blocks[::length] = 0.
    with np.errstate(over='raise', under='raise', invalid='raise'):
        return np.exp(blocks.reshape(-1, length).cumsum(1).ravel()[:len(x)])


def game(rows, side):
    """Use only the sibling, never the update fitted on this game's actions."""
    # E662 validates probabilities and the binary/full-menu KL identities.
    reference = score.game(rows, side)[-1]
    seat = rows[rows[:, 1] == side]
    live = seat[:, 2] > 1
    forced = seat[~live]
    require((rows[:, 0] == rows[0, 0]).all() and (forced[:, 6] == 1).all()
            and (forced[:, 7:] == 0).all(), 'Wrong game or nontrivial forced move')
    a = seat[live]
    z, v = a[0, 4], a[:, 5]
    adv = score.advantage(v, z).astype(np.float32).astype(float)
    log_ratios = seat[:, OTHER] - seat[:, DIVERGENCE]
    d = np.expm1(log_ratios[live])
    raw = d*adv
    clipped = np.minimum(raw, np.clip(d, -.2, .2)*adv)
    terms = np.column_stack((a[:, OTHER]*adv, raw, clipped))
    # E603 control variate for a change over the whole seat trajectory,
    # expressed as signed result (-1/+1) to match the PPO advantage.
    _, change = path(log_ratios[live], (1+v)/2, (1+z)/2, 1.)
    result = []
    for name, (length, cap) in {'ordinary': (16, None), **CONFIGS}.items():
        prefix = np.ones(len(a)) if name == 'ordinary' else earlier(log_ratios, length)[live]
        w = prefix if cap is None else prefix.clip(1/cap, cap)
        result.append([len(a), len(seat), (len(seat)+length-1)//length, (abs(d) > .2).sum(),
                       ((prefix < .8) | (prefix > 1.2)).sum(), (w != prefix).sum(),
                       w.sum(), w @ w, abs(w-1).sum(), a[:, DIVERGENCE].sum(), 2*change[-1], *(w @ terms)])
    result = np.array(result)
    require(np.isfinite(result).all()
            and np.allclose(result[0, LINEAR:], reference[[score.LINEAR, score.RAW, score.CLIPPED]],
                            atol=1e-11, rtol=1e-10)
            and abs(.2*result[0, KL]-reference[score.FULL]) < 1e-11, 'Changed E662 control')
    return result


def risks(lanes, draws):
    """E548 cross-game squared bias plus sampling variance, separately per lane.

    Compare unpenalized clipped gains against the same E603 terminal target.
    Use a fixed number of choices per lane for scaling, then average risks
    so opposite biases on different sibling updates cannot cancel.
    """
    results = []
    for lane in lanes:
        scale = 1000*len(lane)/lane[:, 0, N].sum()
        target = scale*lane[:, 0, TERMINAL]
        results.append([estimate(scale*lane[:, i, CLIPPED], target, draws)['risk'] for i in (0, 1)])
    base, weighted = np.mean(results, axis=0)
    return dict(ordinary=base[0], weighted=weighted[0], difference=score.interval(weighted-base))


def summarize(lanes, draws):
    totals = lanes.sum(0)
    samples = (draws @ totals.reshape(len(totals), -1)).reshape(len(draws), *totals.shape[1:])
    base, primary = samples[:, 0], samples[:, 1]
    scale = 1000/base[:, N]

    def metrics(x):
        first = x[0]
        return dict(blocks=int(first[BLOCKS]), prefix_outside=int(first[PREFIX]), capped=int(first[CAPPED]),
                    mean_weight=first[WEIGHT]/first[N], mean_abs_change=first[SHIFT]/first[N],
                    ess_fraction=first[WEIGHT]**2/(first[N]*first[SQUARE]),
                    clipped=score.interval(scale*x[:, CLIPPED]),
                    clipped_less_cost=score.interval(scale*(x[:, CLIPPED]-.2*x[:, KL])),
                    clipped_change=score.interval(scale*(x[:, CLIPPED]-base[:, CLIPPED])))

    lane = lanes.sum(1)
    return dict(games=lanes.shape[0]*lanes.shape[1], observations=int(base[0, OBS]),
                choices=int(base[0, N]), individual_outside=int(base[0, SINGLE]),
                full_kl=score.interval(scale*base[:, KL]), terminal=score.interval(scale*base[:, TERMINAL]),
                ordinary=metrics(base), **{k: metrics(samples[:, i]) for i, k in enumerate(CONFIGS, 1)},
                linear_change=score.interval(scale*(primary[:, LINEAR]-base[:, LINEAR])),
                raw_change=score.interval(scale*(primary[:, RAW]-base[:, RAW])),
                normalized_change=score.interval(1000*primary[:, CLIPPED]/primary[:, WEIGHT]
                                                 - scale*base[:, CLIPPED]),
                clipped_change_by_lane=(1000*(lane[:, 1, CLIPPED]-lane[:, 0, CLIPPED])/lane[:, 0, N]).tolist(),
                terminal_risk=risks(lanes, draws))


def report(folder):
    # phase_signal.load (also used by E662) checks file hashes, archive
    # identity, stride, schema and all 430 ordinary games in each lane.
    jobs = dict(E510=score.ORDERED, E516=score.SOURCES['cloud-curve-e398'])
    groups = {name: score.load(folder, cohort, measure=game) for name, cohort in jobs.items()}
    groups['pooled'] = np.concatenate(list(groups.values()))
    require(groups['pooled'].shape == (8, score.GAMES, 2, 1+len(CONFIGS), CLIPPED+1)
            and tuple(groups['pooled'][:, :, :, 0, N].sum((0, 1))) == (343538, 843031),
            'Wrong held-out coverage')
    for name, cohort in jobs.items():
        for i, job in enumerate(cohort):
            groups[job] = groups[name][2*i:2*i+2]
    counts = np.random.default_rng(SEED).multinomial(score.GAMES, np.full(score.GAMES, 1/score.GAMES),
                                                     size=score.DRAWS)
    # Resample each registration index jointly across all eight lanes, both seats and all variants.
    draws = np.vstack((np.ones(score.GAMES, dtype=counts.dtype), counts))
    return dict(parent=PARENT, captures=TABLES, seed=SEED, draws=score.DRAWS, registrations=score.GAMES,
                lanes={k: [f'{job}/{i}' for job in v for i in (0, 1)] for k, v in jobs.items()},
                settings=CONFIGS,
                seats={side: {k: summarize(x[:, :, i], draws) for k, x in groups.items()}
                       for i, side in enumerate(score.SIDES)},
                note='Gains and KL per 1000 voluntary actions. Only the pre-action prefix weights change. '
                     'The full-menu KL cost stays fixed at .2 times KL. Entropy omitted in both. '
                     'Terminal risk uses squared units. The cross-game estimate can be negative. '
                     'The cohorts share one parent and registration grid. Intervals condition on fixed '
                     'policies and FP32 replay of BF16 actions. No new update or playing-strength estimate.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False))
