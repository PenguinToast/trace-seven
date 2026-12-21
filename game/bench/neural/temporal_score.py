"""E1020. Temporal curvature on held, audited Scratch menus.

Run temporal_score.py TABLE SHA256. No action labels or advantages are
used when matching policy displacement. The reported intervals condition
on the policies and calibration partition, not on a new training seed.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from temporal_capture import CALIBRATION, SIZE, TEST, require


class Menus:
    """Flatten only the legal actions. Each update contributes its own GRU history."""

    def __init__(self, counts, logits):
        require(counts.ndim == 1 and len(counts) and np.all(counts == counts.astype(int))
                and np.all(counts > 1) and logits.shape == (int(counts.sum()), 3)
                and np.isfinite(logits).all(), 'Invalid voluntary menus')
        self.start = counts.astype(int).cumsum() - counts.astype(int)
        self.ids = np.repeat(np.arange(len(counts)), counts.astype(int))
        a, b, c = logits.astype(np.float64).T
        self.logp = self.normalize(c)
        self.p = np.exp(self.logp)
        # The A, B, C ages are 240, 120 and zero completed updates.
        # Both mixtures lag 30 updates. Their difference is a second
        # finite difference divided by 16; a linear trend cancels.
        self.past = b-c
        self.lag = self.past/4
        self.smooth = ((a-c) + 2*self.past)/16

    def total(self, values):
        return np.add.reduceat(values, self.start)

    def normalize(self, logits):
        z = logits - np.maximum.reduceat(logits, self.start)[self.ids]
        return z - np.log(self.total(np.exp(z)))[self.ids]

    def change(self, delta):
        ell = self.normalize(self.logp + delta)
        return ell-self.logp, -self.total(self.p*(ell-self.logp))

    def match(self, calibration):
        """Bisection in the fixed B−C logit direction, independent of chosen moves."""
        require(calibration.shape == self.start.shape and calibration.dtype == bool
                and calibration.any() and not calibration.all(), 'Need disjoint calibration and test')
        def mean_kl(delta):
            return float(self.change(delta)[1][calibration].mean())
        target = mean_kl(self.smooth)
        require(0 < target < mean_kl(self.past), 'Cannot match KL within the two latest snapshots')
        lo, hi = 0., 1.
        # d KL(p || softmax(c+r*(b-c))) / dr is the integral
        # from 0 to r of the nonnegative conditional variance of b-c.
        for _ in range(35):
            r = (lo+hi)/2
            if mean_kl(r*self.past) < target:
                lo = r
            else:
                hi = r
        require(abs(mean_kl(r*self.past)/target-1) < 1e-7, 'KL calibration failed')
        return r, target

    def surrogate(self, delta, index, advantage):
        ratio, kl = self.change(delta)
        rho = np.exp(ratio[index])
        # Subtract the behavior objective first; no entropy or KL penalties.
        gain = np.minimum((rho-1)*advantage, (rho.clip(.8, 1.2)-1)*advantage)
        return gain, kl, (np.abs(rho-1) > .2).astype(float)


def totals(labels, logits):
    require(labels.ndim == 2 and labels.shape[1] == 6 and np.isfinite(labels).all()
            and np.array_equal(labels[:, :4], labels[:, :4].astype(int)), 'Invalid table')
    game, seat, counts, choice = labels[:, :4].astype(int).T
    require(np.all((choice >= 0) & (choice < counts)) and np.all((seat == 0) | (seat == 1))
            and np.all((game >= 0) & (game < SIZE)), 'Invalid action or game')
    menu = Menus(counts, logits)
    calibration = game < CALIBRATION
    scale, target = menu.match(calibration)
    index = menu.start + choice
    actor, terminal = labels[:, 4:].T
    arms = {'smooth': menu.smooth, 'lag': menu.lag, 'match': scale*menu.past}
    gains = {k: menu.surrogate(v, index, actor) for k, v in arms.items()}
    scores = {}
    for name, control in [('current', 0.), ('lag', arms['lag']), ('match', arms['match'])]:
        direction = menu.smooth-control
        centered = direction - menu.total(menu.p*direction)[menu.ids]
        variance = menu.total(menu.p*centered**2)
        entropy = -.003*menu.total(menu.p*centered*menu.logp)
        finite = gains['smooth'][0] - (0. if name == 'current' else gains[name][0])
        scores[name] = (centered[index]*actor, centered[index]*terminal, variance, entropy, finite)
    # Accumulate by registration, learner and seat. Keep the per-game
    # denominators, so each bootstrap resample recomputes the RMS scale.
    parts = [np.ones(len(game)), *(a for k in arms for a in gains[k][1:]),
             *(a for k in scores for a in scores[k])]
    sums = np.zeros((SIZE, 2, len(parts)))
    np.add.at(sums, (game, seat), np.column_stack(parts))
    held = sums[CALIBRATION:]
    require(np.all(held[:, :, 0] > 0) and np.isfinite(held).all(), 'Unscorable held seat')
    return dict(scale=scale, target=target, calibrated=int(calibration.sum())), held


def rates(points):
    n = points[:, 0]
    row = dict(zip(('kl_smooth', 'clip_smooth', 'kl_lag', 'clip_lag', 'kl_match', 'clip_match'),
                   (points[:, 1:7]/n[:, None]).T, strict=True))
    row['kl_ratio'] = row['kl_match']/row['kl_smooth']
    for i, k in enumerate(('current', 'lag', 'match')):
        actor, terminal, variance, entropy, finite = points[:, 7+i*5:12+i*5].T
        require(np.all(variance > 0), 'Degenerate temporal contrast')
        rms = np.sqrt(variance/n)
        for metric, value in (('rms', rms), ('actor', 1000*actor/n/rms),
                              ('terminal', 1000*terminal/n/rms), ('entropy', 1000*entropy/n/rms),
                              ('clipped', 1000*finite/n)):
            row[k+'_'+metric] = value
    return row


def summary(tables):
    require(len(tables) == 4 and all(t.shape == (TEST, 2, 22) for t in tables), 'Missing paired learners')
    boot = np.random.default_rng(1020).multinomial(TEST, np.full(TEST, 1/TEST), size=4000)
    draw = np.vstack([np.ones(TEST, dtype=int), boot])
    report = {}
    for s, seat in enumerate(('corp', 'runner')):
        lanes = [rates(draw @ table[:, s]) for table in tables]
        result = dict(counts=[int(x[:, s, 0].sum()) for x in tables],
                      lanes=[{k: float(v[0]) for k, v in lane.items()} for lane in lanes])
        for key, which in [('all', range(4)), ('3e-6', (0, 3)), ('6e-6', (1, 2))]:
            row = {}
            for k in lanes[0]:
                x = np.mean([lanes[i][k] for i in which], axis=0)
                row[k] = [float(x[0]), *np.quantile(x[1:], [.025, .975]).tolist()]
            result[key] = row
        report[seat] = result
    return report


def report(path, pin):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed capture')
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        records = json.loads(data['records'].item())
        require([r['key'] for r in records] == [f'credit-{j}-lane{i}' for j in 'ab' for i in (0, 1)]
                and [r['rate'] for r in records] == [3e-6, 6e-6, 6e-6, 3e-6]
                and len({r['marker'] for r in records}) == 4 and len({tuple(r['ids']) for r in records}) == 1
                and len(set(records[0]['ids'])) == SIZE and max(records[0]['ids']) < 430
                and len({h for row in records for h in row['hashes']}) == 12, 'Wrong E1020 inputs')
        fitted, tables = [], []
        for r in records:
            fit, table = totals(data[r['key']+'-labels'], data[r['key']+'-logits'])
            fitted.append(fit)
            tables.append(table)
    return dict(capture=pin, calibration=fitted, **summary(tables))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('table', type=Path)
    cli.add_argument('sha256')
    args = cli.parse_args()
    print(json.dumps(report(args.table, args.sha256), allow_nan=False))
