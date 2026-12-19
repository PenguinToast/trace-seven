"""Subsample intact recurrent blocks after complete, audited on-policy credit.

One independent draw per pair per PPO pass. Conditional on a minibatch and
behavior data, inverse inclusion weights recover its original objective in
expectation, before optimizer clipping. Optimizer trajectories can differ.
"""
from dataclasses import dataclass
import hashlib

import numpy as np


def priority(advantages, logp, values, returns, voluntary):
    """Squared proxies for the chosen logit and pre-tanh critic gradients."""
    policy = advantages * -np.expm1(logp) * voluntary
    critic = .5 * (values - returns) * (1 - values**2)
    return policy**2 + critic**2


def probabilities(scores, mode):
    """Match large and small scores within a shuffled, shape-bucketed batch."""
    if mode not in ('uniform', 'priority') or scores.ndim != 1 or len(scores) == 0:
        raise ValueError('Expected a nonempty block draw')
    if not np.isfinite(scores).all() or (scores < 0).any():
        raise ValueError('Invalid block priorities')
    order = np.argsort(scores, kind='stable')
    k = len(order)//2
    low, high = order[:k], order[::-1][:k]
    odds = np.full(k, .5)
    if mode == 'priority':
        lower, upper = scores[low], scores[high]
        np.divide(lower, lower + upper, out=odds, where=upper > 0)
        # No block has less than one chance in five, including pure context.
        np.clip(odds, .2, .5, out=odds)
    return low, high, odds, order[k:len(order)-k]


@dataclass(frozen=True)
class Draw:
    weights: np.ndarray
    steps: int
    choices: int
    following: int


class Population:
    """One frozen population per update. The learner sees only complete blocks."""
    def __init__(self, sequences, length):
        if not sequences or type(length) is not int or length < 1:
            raise ValueError('Expected credited histories and a positive block length')
        self.length = length
        self.index = {}
        stats, score = [], []
        for seq in sequences:
            n = len(seq.rows)
            if (not n or seq.value_weights is not None or seq.behavior is None or len(seq.behavior) != n
                    or np.shape(seq.returns) != (n,) or np.shape(seq.advantages) != (n,)):
                raise ValueError('Expected full ordinary GAE before selecting blocks')
            pos = np.arange(0, n, length)
            active = np.fromiter((int(r[1]) > 1 for r in seq.rows), bool, n)
            logp = np.fromiter((x[0] for x in seq.behavior), float, n)
            values = np.fromiter((x[1] for x in seq.behavior), float, n)
            if (logp > 0).any() or not np.isfinite(logp).all() or (np.abs(values) > 1).any():
                raise ValueError('Invalid frozen policy or value')
            energy = priority(seq.advantages, logp, values, seq.returns, active)
            if not np.isfinite(energy).all():
                raise ValueError('Nonfinite credit')
            score.extend(np.sqrt(np.add.reduceat(energy, pos)))
            for start, choices in zip(pos.tolist(), np.add.reduceat(active, pos).tolist(), strict=True):
                key = id(seq), start
                if key in self.index:
                    raise ValueError('Repeated seat history')
                self.index[key] = len(stats)
                stop = min(n, start+length)
                stats.append((stop-start, choices, stop-start-int(stop == n)))
        self.stats = np.asarray(stats, dtype=np.int64)
        self.scores = np.asarray(score, dtype=float)

    def sampler(self, mode, seed, iteration, epoch):
        # Separate entropy from training-deal and ordinary block-shuffle RNGs.
        return Sampler(self, mode, np.random.default_rng([0xB10C, seed, iteration, epoch]))


class Sampler:
    def __init__(self, population, mode, rng):
        self.population = population
        self.mode = mode
        self.rng = rng
        self.selected = np.zeros(len(population.index), dtype=bool)
        self.visits = np.zeros(len(population.index), dtype=np.int64)
        self.digest = hashlib.sha256()
        self.pairs = self.batches = 0

    def select(self, chunk):
        p = self.population
        ids = np.asarray([p.index[id(s), i] for s, i in chunk], dtype=np.int64)
        low, high, odds, odd = probabilities(p.scores[ids], self.mode)
        first = self.rng.random(len(low)) < odds
        chosen = np.concatenate((np.where(first, low, high), odd))
        inverse = np.concatenate((1/np.where(first, odds, 1-odds), np.ones(len(odd))))
        # Restore ordinary within-batch order, keep an odd leftover exactly once.
        order = chosen.argsort()
        chosen = chosen[order]
        weights = np.asarray(inverse[order], dtype='<f4')
        self.digest.update(np.asarray([len(ids), *ids, *ids[chosen]], dtype='<u4').tobytes())
        self.digest.update(weights.tobytes())
        np.add.at(self.visits, ids, 1)
        self.selected[ids[chosen]] = True
        self.pairs += len(low)
        self.batches += 1
        return [chunk[j] for j in chosen], Draw(weights, *p.stats[ids].sum(0).tolist())

    def selected_rows(self, sequences):
        p = self.population
        for seq in sequences:
            for i in range(0, len(seq.rows), p.length):
                if self.selected[p.index[id(seq), i]]:
                    yield seq.rows[i:i+p.length]

    def receipt(self, steps, choices):
        p = self.population
        if (not (self.visits == 1).all() or self.pairs + self.selected.sum() != len(p.index)
                or p.stats[self.selected, :2].sum(0).tolist() != [steps, choices]):
            raise ValueError('Incomplete or repeated sampled PPO blocks')
        return dict(mode=self.mode, batches=self.batches, population_blocks=len(p.index),
                    selected_blocks=int(self.selected.sum()), population_steps=int(p.stats[:, 0].sum()),
                    population_choices=int(p.stats[:, 1].sum()), selection_sha256=self.digest.hexdigest())
