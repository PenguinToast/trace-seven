"""E1052. Equal-KL comparison on fixed Runner main menus only.

From the CPU-only operator game directory, run Python -IB kind_calibration.py
CAPTURE SHA256 [--attempt E1027_ATTEMPT] [--clock]. Keep development sealed.
Coverage means one independent draw from each recorded menu, conditional on
those fixed visits. No changed action generates subsequent observations.
"""
import argparse
from dataclasses import dataclass
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from time import perf_counter_ns

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import kind_capture
from kind_temperature import adjust
from list_report import clusters
from play_prior import COMMON
from seat_transfer import partition


ARMS = ('ordinary', 'common', 'flat', 'kind')
METRICS = ('kinds', 'plays', 'rare_choices', 'rare_kinds', 'kl', 'tv')
SEED = 1052


def read(path, pin, attempt=None):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Capture changed')
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        records, pairs = (json.loads(str(data[k])) for k in ('records', 'pairs'))
        require(str(data['actor']) == kind_capture.ACTOR and len(pairs) == kind_capture.source.ORDINARY
                and [(row['job'], row['lane']) for row in records] ==
                    [(j, l) for j in ('cache-a', 'cache-b') for l in ('lane0', 'lane1')]
                and len({r['parent'] for r in records}) == len({r['marker'] for r in records}) == 4,
                'Unexpected cohort')
        tables = []
        for i, record in enumerate(records):
            table = {k: data[str(i)+'_'+k] for k in ('deal', 'width', 'kind', 'card', 'logits', 'counts')}
            counts, deal, widths = table['counts'], table['deal'], table['width']
            require(counts.shape == (len(pairs),) and np.all(counts > 0)
                    and counts.sum() == record['voluntary'] <= record['rows']
                    and deal.shape == widths.shape == (record['main'],) and np.all(widths > 1)
                    and 0 <= deal.min() <= deal.max() < len(pairs)
                    and np.all(np.bincount(deal, minlength=len(counts)) <= counts)
                    and all(table[k].shape == (widths.sum(),) for k in ('kind', 'card', 'logits'))
                    and 1 <= table['kind'].min() <= table['kind'].max() < 128
                    and np.isfinite(table['logits']).all(), 'Bad capture')
            tables.append(table)
    if attempt is not None:
        course, selected, current = kind_capture.source.sources(attempt.absolute())
        require(pairs == current, 'Different games')
        for record, (name, lane, _, marker, *_) in zip(records, selected, strict=True):
            require((name, lane, marker, course.parents[name][lane]['checkpoint']) ==
                    tuple(record[k] for k in ('job', 'lane', 'marker', 'parent')), 'Changed evidence')
    return tables, pairs


@dataclass
class Menus:
    owner: np.ndarray
    widths: np.ndarray
    kinds: np.ndarray
    cards: np.ndarray
    logp: np.ndarray
    counts: np.ndarray
    menu: np.ndarray
    start: np.ndarray
    kind_keys: np.ndarray
    kind_idx: np.ndarray
    kind_mass: np.ndarray

    @classmethod
    def from_tables(cls, tables, ids):
        # Each side of the split contains all four chance streams together.
        # Do the split before computing any statistics or temperatures.
        def cat(field):
            return np.concatenate([t[field] for t in tables])
        width = cat('width').astype(np.int64)
        n = len(tables[0]['counts'])
        owners = np.concatenate([t['deal'].astype(np.int64)+i*n for i, t in enumerate(tables)])
        mask = np.isin(owners % n, ids)
        keep = np.repeat(mask, width)
        width, owners = width[mask], owners[mask]
        counts = cat('counts') * np.isin(np.arange(n*len(tables)) % n, ids)
        menu = np.repeat(np.arange(len(width)), width)
        starts = width.cumsum()-width
        kinds = cat('kind')[keep].astype(np.int64)
        logp = normalize(cat('logits')[keep].astype(np.float64), starts, menu)
        keys, idx = np.unique(menu*128+kinds, return_inverse=True)
        # Stable even for actions that underflow at ordinary FP32 precision.
        peak = np.full(len(keys), -np.inf)
        np.maximum.at(peak, idx, logp)
        mass = peak + np.log(np.bincount(idx, weights=np.exp(logp-peak[idx])))
        return cls(owners, width, kinds, cat('card')[keep], logp, counts, menu, starts, keys, idx, mass)

    def direction(self, arm):
        if arm == 'common':
            return (self.kinds == 4).astype(float)
        if arm == 'kind':
            return -self.kind_mass[self.kind_idx]
        if arm == 'flat':
            return -self.logp
        require(arm == 'ordinary', 'Unknown intervention')
        return np.zeros_like(self.logp)

    def policy(self, direction, scale):
        changed = normalize(self.logp+direction*scale, self.start, self.menu)
        kl = np.add.reduceat(np.exp(self.logp)*(self.logp-changed), self.start)
        return np.exp(changed), kl

    def fit(self):
        # Match the actual E734 adjustment on today's frozen schedules.
        # Denominator includes unchanged voluntary decisions outside main.
        _, reference = self.policy(self.direction('common'), COMMON)
        target = reference.sum()
        require(target > 0, 'No common-offset movement')
        scales = dict(ordinary=0., common=COMMON)
        for arm in ('flat', 'kind'):
            direction = self.direction(arm)
            lo, hi = 0., 1.
            require(self.policy(direction, hi)[1].sum() > target, 'Cannot attain target KL')
            for _ in range(40):
                mid = (lo+hi)/2
                if self.policy(direction, mid)[1].sum() < target:
                    lo = mid
                else:
                    hi = mid
            scales[arm] = hi
            require(np.isclose(self.policy(direction, hi)[1].sum(), target, rtol=1e-8, atol=1e-10),
                    'Wrong training KL')
        return scales, float(target/self.counts.sum())

    def score(self, arm, scale):
        p = np.exp(self.logp)
        q, kl = self.policy(self.direction(arm), scale)
        tv = .5*np.add.reduceat(abs(p-q), self.start)
        games = len(self.counts)
        def by_game(x):
            return np.bincount(self.owner, weights=x, minlength=games)
        kinds = np.bincount(self.kind_idx, weights=q)
        kind_coverage = distinct(self.owner[self.kind_keys//128], self.kind_keys % 128, kinds, games)
        plays = self.kinds == 4
        # Multiple legal actions can play the same title. Sum those before
        # taking the product of miss probabilities across independent draws.
        keys, idx = np.unique(self.menu[plays]*65536+self.cards[plays], return_inverse=True)
        play_coverage = distinct(self.owner[keys//65536], keys % 65536, np.bincount(idx, weights=q[plays]), games)
        rare = by_game(np.add.reduceat(q*(p < .001), self.start))
        rare_kinds = np.bincount(self.owner[self.kind_keys//128],
                                 weights=kinds*(self.kind_mass < np.log(.01)), minlength=games)
        metrics = np.stack((kind_coverage, play_coverage, rare, rare_kinds, by_game(kl), by_game(tv)), axis=1)
        require(np.isfinite(metrics).all(), 'Nonfinite comparison')
        # Diagnose which kinds account for aggregate changes. All use the
        # fixed calibration. No per-kind temperatures or exposure targets.
        by_kind = {}
        tag, owner = self.kind_keys % 128, self.owner[self.kind_keys//128]
        n = np.count_nonzero(self.counts)
        for k in np.unique(tag):
            match = tag == k
            hits = distinct(owner[match], tag[match], kinds[match], games)
            by_kind[int(k)] = [float(hits.sum()/n), float(kinds[match].sum()/n),
                               float(kinds[match & (self.kind_mass < np.log(.01))].sum()/n)]
        require(np.isclose(sum(row[0] for row in by_kind.values()), kind_coverage.sum()/n)
                and np.isclose(sum(row[1] for row in by_kind.values()), len(self.owner)/n)
                and np.isclose(sum(row[2] for row in by_kind.values()), rare_kinds.sum()/n),
                'Incomplete kind accounting')
        return metrics, dict(by_kind=by_kind, kl_p99_main=float(np.quantile(kl, .99)), kl_max=float(kl.max()),
                             rare_choice_max=float(q[p < .001].max(initial=0.)))


def normalize(logits, starts, menu):
    centered = logits-np.maximum.reduceat(logits, starts)[menu]
    return centered-np.log(np.add.reduceat(np.exp(centered), starts))[menu]


def distinct(owner, label, mass, n):
    """Expected distinct labels per game if each observed menu receives one draw."""
    require((mass >= 0).all() and (mass <= 1+1e-10).all(), 'Invalid category probability')
    codes, index = np.unique(owner*65536+label, return_inverse=True)
    miss = np.ones(len(codes))
    np.multiply.at(miss, index, np.maximum(0., 1.-mass))
    return np.bincount(codes//65536, weights=1.-miss, minlength=n)


def summarize(pairs, ids, scores, counts, *, draws=4000):
    """Paired intervals conditional on fit parameters and recorded visits."""
    groups = [g for g in clusters(pairs) if np.isin(g, ids).any()]
    require(sorted(np.concatenate(groups)) == sorted(ids), 'A repeated list crossed the split')
    n = len(pairs)
    # [stream, registration, arm, metric], aligned for the four learners.
    totals = scores.reshape(-1, n, len(ARMS), len(METRICS))
    lanes = totals.shape[0]
    game = totals.sum(0)
    choices = counts.reshape(lanes, n).sum(0)
    table = np.stack([game[g].sum(0) for g in groups])
    weights = np.random.default_rng(SEED).multinomial(len(groups), np.full(len(groups), 1/len(groups)), size=draws)
    sizes = np.array([len(g)*lanes for g in groups])
    vol = np.array([choices[g].sum() for g in groups])

    def mean(sums, games, voluntary):
        # First four measures per game. KL and TV per voluntary Runner menu.
        return np.concatenate((sums[..., :4]/games, sums[..., 4:]/voluntary), axis=-1)
    boot = mean(np.einsum('ij,jkm->ikm', weights, table),
                (weights @ sizes)[:, None, None], (weights @ vol)[:, None, None])
    pooled = mean(table.sum(0), sizes.sum(), vol.sum())
    per = mean(totals[:, ids].sum(1), len(ids), counts.reshape(lanes, n).sum(1)[:, None, None])
    result = {}
    for i, arm in enumerate(ARMS):
        out = dict(mean=pooled[i].tolist(), streams=per[:, i].tolist())
        if arm != 'kind':
            delta = boot[:, -1] - boot[:, i]
            out.update(kind_minus_arm=(pooled[-1]-pooled[i]).tolist(),
                       paired95=np.quantile(delta, [.025, .975], axis=0).tolist())
        result[arm] = out
    return dict(groups=len(groups), games=int(sizes.sum()), voluntary=int(vol.sum()),
                metrics=METRICS, estimates=result)


@torch.inference_mode()
def check_transform(menus, scales, clock=False):
    """Compare all changed probabilities with the independent FP64 calculation.

    Optional CPU times include the final log softmax on recorded main menus.
    Input assembly is outside the timer. No claim about full training speed.
    """
    q = menus.policy(menus.direction('kind'), scales['kind'])[0]
    order = np.random.default_rng(SEED).permutation(len(menus.owner))
    errors = []
    times = {a: [] for a in ARMS}
    for first in range(0, len(order), 384):
        ids = order[first:first+384]
        widths = menus.widths[ids]
        cols = np.arange(widths.max())[None]
        valid = cols < widths[:, None]
        index = (menus.start[ids, None]+cols)[valid]
        state = torch.zeros((len(ids), 48), dtype=torch.int32)
        state[:, :2] = 1
        state[:, 3] = 2
        actions = torch.zeros((*valid.shape, 36), dtype=torch.int32)
        logits = torch.full(valid.shape, -torch.inf, dtype=torch.float32)
        logits[valid] = torch.from_numpy(menus.logp[index]).float()
        actions[..., 1][valid] = torch.from_numpy(menus.kinds[index]).int()
        temperature = 1./(1.-scales['kind'])
        def batch(arm):
            if arm == 'kind':
                changed = adjust(state, actions, logits, temperature)
            elif arm == 'common':
                changed = logits + (actions[..., 1] == 4)*COMMON
            elif arm == 'flat':
                changed = logits*(1.-scales['flat'])
            else:
                changed = logits
            return changed.log_softmax(1)
        out = batch('kind')
        require(torch.equal(out.isfinite(), torch.from_numpy(valid)), 'Changed legal mask')
        errors.append(float(abs(out[valid].exp().numpy()-q[index]).max()))
        if clock and len(ids) == 384 and first < 40*384:
            for arm in ARMS:
                batch(arm)
            for offset in range(len(ARMS)):
                for arm in ARMS[offset:]+ARMS[:offset]:
                    start = perf_counter_ns()
                    batch(arm)
                    times[arm].append((perf_counter_ns()-start)/1e3)
    require(max(errors) < 3e-6, 'Independent implementation disagrees')
    result = dict(max_abs_error=max(errors))
    if clock:
        result.update(samples=len(times['kind']), menus_per_batch=384,
                      median_us={a: float(np.median(t)) for a, t in times.items()})
    return result


def report(tables, pairs, *, clock=False):
    fit, held = partition(pairs)
    train = Menus.from_tables(tables, fit)
    scales, target = train.fit()
    test = Menus.from_tables(tables, held)
    values, tails = {}, {}
    for arm in ARMS:
        values[arm], tails[arm] = test.score(arm, scales[arm])
    result = summarize(pairs, held, np.stack(list(values.values()), axis=1), test.counts)
    return dict(fit=len(fit), held=len(held), fit_main=len(train.owner), held_main=len(test.owner),
                fit_kl=target, common=COMMON,
                temperatures={a: 1./(1.-scales[a]) for a in ('flat', 'kind')},
                kind_metrics=('games_with_kind_fraction', 'draws_per_game', 'rare_kind_draws_per_game'),
                tails=tails, check=check_transform(test, scales, clock), **result)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('path', type=Path)
    cli.add_argument('pin')
    cli.add_argument('--attempt', type=Path)
    cli.add_argument('--clock', action='store_true')
    args = cli.parse_args()
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(5)
    print(json.dumps(report(*read(args.path, args.pin, args.attempt), clock=args.clock), allow_nan=False))
