"""E555. Reweight recorded E510/E516 actor terms on typed main-phase choices.

From game/ run python -B bench/neural/phase_signal.py .neural/update-e510
Uses NumPy only. These are frozen FP32 replays of BF16 behavior, before
clipping or optimization. No new update, counterfactual play or win estimate.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from credit_risk import GAMES, TABLES
from dual_report import require
from paired_credit import advantage
from update_transfer import FIELDS, ORDERED, SOURCES


SIDES = ('corp', 'runner')
PHASES = ('main', 'response', 'rest')
N, CREDIT, SELECTED, LOWER, UPPER, OWN, SIBLING = range(7)


def game(rows, side):
    """Compute ordinary voluntary credit through phase boundaries, then partition."""
    active = rows[(rows[:, 1] == side) & (rows[:, 2] > 1)]
    require(len(active) and active[0, 4] in (-1, 1) and np.all(active[:, 4] == active[0, 4])
            and (abs(active[:, 5]) <= 1).all() and ((active[:, 6] >= 0) & (active[:, 6] <= 1)).all(),
            'Invalid forecasts or result')
    a = advantage(active[:, 5], active[0, 4]).astype(np.float32).astype(float)
    m, phase, p = active[:, 2], active[:, 3], active[:, 6]
    g2 = (a * (1-p))**2
    # Only p(chosen) survived replay. The rest of the mass can be uniformly
    # split across m-1 logits or concentrated on one. Both bounds agree at m=2.
    terms = np.column_stack((np.ones(len(a)), a*a, g2, g2*m/(m-1), 2*g2,
                             a*active[:, 7], a*active[:, 8]))
    return np.stack([terms[mask].sum(0) for mask in (phase == 2, phase == 6, (phase != 2) & (phase != 6))])


def load(folder, jobs, *, measure=game):
    lanes = []
    for job, archive in jobs.items():
        path = folder/f'{job}-1.npz'
        require(not path.is_symlink() and path.stat().st_size < 40 << 20, 'Wrong capture')
        raw = path.read_bytes()
        require(sha256(raw).hexdigest() == TABLES[job], 'Changed E510/E516 capture')
        with np.load(BytesIO(raw), allow_pickle=False) as data:
            require(data['job'].item() == job and data['archive'].item() == archive
                    and data['stride'].item() == 1 and tuple(data['fields']) == FIELDS,
                    'Wrong update or schema')
            for key in ('lane0', 'lane1'):
                rows = data[key]
                ids, counts = np.unique(rows[:, 0], return_counts=True)
                require(np.array_equal(ids, np.arange(GAMES)), 'Expected all ordinary games')
                ordered = rows[rows[:, 0].argsort(kind='stable')]
                lanes.append([[measure(group, side) for side in (0, 1)]
                              for group in np.split(ordered, counts.cumsum()[:-1])])
    return np.array(lanes)


def bootstrap(lanes, rng, draws):
    """One unweighted point, then paired resamples of whole games within each fixed lane."""
    shape = lanes.shape[2:]
    total = np.zeros((draws+1, *shape))
    for lane in lanes:
        n = len(lane)
        weights = rng.multinomial(n, np.full(n, 1/n), size=draws)
        total[0] += lane.sum(0)
        total[1:] += (weights @ lane.reshape(n, -1)).reshape(draws, *shape)
    return total


def calibration(pooled):
    """Fit once per seat. Never divide by a live game, minibatch or bootstrap count."""
    main, total = pooled[0], pooled.sum(0)
    require(total[N] > 0 and total[SELECTED] > 0, 'Missing voluntary gradient signal')
    return dict(mean=1 + main[N]/total[N], selected_rms=np.sqrt(1 + 3*main[SELECTED]/total[SELECTED]))


def summarize(samples, fixed):
    main = samples[:, 0]
    rest = samples[:, 1:].sum(1)
    total = main + rest
    each = {}
    for phase, group in zip(PHASES, samples[0], strict=True):
        each[phase] = dict(choices=int(group[N]), selected_energy=group[SELECTED],
                           own=1000*group[OWN]/group[N] if group[N] else None,
                           sibling=1000*group[SIBLING]/group[N] if group[N] else None)

    def rms(a, b):
        return np.sqrt(1 + 3*a/(a+b))

    def arm(d):
        # Ratio of weighted to ordinary whole-menu gradient RMS increases
        # with main energy and decreases with non-main energy.
        lo = rms(main[0, LOWER], rest[0, UPPER])/d
        hi = rms(main[0, UPPER], rest[0, LOWER])/d
        a, b = main[0], rest[0]
        result = dict(denominator=d, mean_weight=(1+a[N]/total[0, N])/d,
                      credit_rms_ratio=rms(a[CREDIT], b[CREDIT])/d,
                      selected_rms_ratio=rms(a[SELECTED], b[SELECTED])/d,
                      menu_rms_ratio_bounds=[lo, hi])
        for name, col in (('own', OWN), ('sibling', SIBLING)):
            old = 1000*total[:, col]/total[:, N]
            new = 1000*(total[:, col]+main[:, col])/(d*total[:, N])
            result[name] = dict(ordinary=old[0], weighted=new[0], delta=new[0]-old[0],
                                paired95=np.quantile((new-old)[1:], [.025, .975]).tolist())
        return result

    return dict(choices=int(total[0, N]), phases=each,
                main_energy_share=main[0, SELECTED]/total[0, SELECTED],
                weighted_main_energy_share=4*main[0, SELECTED]/(4*main[0, SELECTED]+rest[0, SELECTED]),
                **{key: arm(d) for key, d in fixed.items()})


def report(folder, draws=4000):
    rng = np.random.default_rng(555)
    cohorts = {'E510': bootstrap(load(folder, ORDERED), rng, draws),
               'E516': bootstrap(load(folder, SOURCES['cloud-curve-e398']), rng, draws)}
    cohorts['pooled'] = sum(cohorts.values())
    ref = cohorts['pooled'][0]
    require([(s[0, N], s[:, N].sum()) for s in ref] == [(147881, 343538), (181554, 843031)],
            'Changed voluntary reference')
    fixed = [calibration(seat) for seat in ref]
    return dict(draws=draws, seed=555, note='Own and sibling scores are 1000 times mean advantage times '
                'centered logit change in fixed directions. Paired 95% intervals on the score differences '
                'resample games within lane conditional on the fitted updates and both pooled denominators. '
                'Menu bounds concern logit gradients only, not parameter gradients or playing strength.',
                cohorts={name: {side: summarize(samples[:, i], fixed[i]) for i, side in enumerate(SIDES)}
                         for name, samples in cohorts.items()})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    print(json.dumps(report(parser.parse_args().folder), allow_nan=False, indent=2))
