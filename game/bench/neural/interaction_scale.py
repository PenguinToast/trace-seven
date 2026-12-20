"""CPU-only scale preflight for E789's diagonal action-context residual.

From game/ with CUDA hidden and one BLAS thread run
    python -IB bench/neural/interaction_scale.py --age 10000

Pool E588's 432 histories for an ordinary-sized two-pass schedule. Also
train on 216 histories at a time and score only the disjoint lane. This
is a frozen .8 GAE gradient calculation, not a replay of live PPO. It
omits evolving logits/features, entropy, KL, ratio clipping, and the base
network's contribution to global clipping. Report head-only gradient
norms before clipping. E510/E516 sibling updates set the observed scale.
"""
import argparse
from dataclasses import dataclass
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
from types import SimpleNamespace

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bilinear_gradient import games
from dual_report import require
from menu_gradient import PINS, reply
from paired_exposure import PINS as SHAPES


RATE = 3e-6
SEEDS = (541, 547, 557, 563, 601, 607, 613, 617)


@dataclass
class Metric:
    count: int
    games: int
    gram: np.ndarray
    trajectory: np.ndarray
    actor: np.ndarray
    sibling: float

    def __add__(self, other):
        return Metric(self.count+other.count, self.games+other.games, self.gram+other.gram,
                      self.trajectory+other.trajectory, self.actor+other.actor, self.sibling+other.sibling)

    def score(self, direction):
        """Average across shuffle seeds, preserving whole trajectory sums."""
        w = np.atleast_2d(direction).astype(float)
        rms = np.sqrt(np.sum((w @ self.gram)*w, axis=1).mean()/self.count)
        whole = np.sqrt(np.sum((w @ self.trajectory)*w, axis=1).mean()/self.games)
        alignment = 1000*(w @ self.actor).mean()/self.count
        reference = np.sqrt(self.sibling/self.count)
        return dict(choices=self.count, games=self.games, rms=rms, trajectory_rms=whole,
                    sibling_rms=reference, fraction=rms/reference, actor_per_1k=alignment,
                    actor_per_1k_unit_rms=alignment/rms if rms else None)


def prepare(data, shape, scores, start):
    """Bind E519 forced/voluntary block shapes and E510 sibling metric to E588."""
    active = shape[:, 3] > 1
    signature = np.column_stack([data[k] for k in ('game', 'seat', 'count', 'phase')])
    require(np.array_equal(shape[active][:, [0, 1, 3, 4]], signature)
            and np.array_equal(scores[:, :4], signature), 'Mismatched E588 decisions')
    indices = np.full(len(shape), -1, dtype=int)
    indices[active] = start+np.arange(len(signature))
    sequences = {}
    for key, row, index in zip(shape[:, 0]*2+shape[:, 1], shape[:, 2:4], indices, strict=True):
        sequences.setdefault(key, []).append((*row, index))
    require(len(sequences) == 2*len(np.unique(data['game'])), 'Missing seat sequence')
    sequences = [SimpleNamespace(rows=sequences[key]) for key in sorted(sequences)]

    # At zero weight, d log pi / d W = (move - mean move) * context.
    # Both archived chosen and independent draw are already centered.
    gradient = np.asarray(data['chosen']*data['context'], dtype=np.float32)
    draw = np.asarray(data['draw']*data['context'], dtype=np.float32)
    metrics = []
    for seat in (0, 1):
        _, histories = games(data, seat)
        sums = []
        for ix, _, credit in histories:
            gradient[ix] *= credit[:, None].astype(np.float32)
            sums.append(draw[ix].sum(axis=0, dtype=float))
        rows = data['seat'] == seat
        x, total = draw[rows].astype(float), np.stack(sums)
        metrics.append(Metric(len(x), len(total), x.T @ x, total.T @ total,
                              gradient[rows].sum(axis=0, dtype=float), scores[rows, 10].sum()))
    return sequences, gradient, metrics


def load():
    lanes, features, seats, metrics = [[], []], [], [], [None, None]
    start = 0
    require(not np.intersect1d(reply.games(0), reply.games(1)).size, 'Overlapping registration folds')
    for job, pin in PINS.items():
        tables, _ = reply.read(job, reply.DEST/f'{job}.npz', pin)
        raw = (reply.ROOT/'update-e510'/f'{job}-1.npz').read_bytes()
        require(sha256(raw).hexdigest() == reply.TABLES[job], 'Changed E510 archive')
        with np.load(BytesIO(raw), allow_pickle=False) as scores:
            require(tuple(scores['fields']) == reply.transfer.FIELDS
                    and scores['fields'][10] == 'var_other', 'Unknown reference field')
            for i, data in enumerate(tables):
                key = f'{job}-{i}'
                bits = (reply.ROOT/'batches-e519'/f'{key}.npz').read_bytes()
                require(sha256(bits).hexdigest() == SHAPES[key], 'Changed E519 archive')
                with np.load(BytesIO(bits), allow_pickle=False) as archive:
                    shape = archive['rows']
                shape = shape[np.isin(shape[:, 0], reply.games(i))]
                rows = scores[f'lane{i}']
                rows = rows[np.isin(rows[:, 0], reply.games(i)) & (rows[:, 2] > 1)]
                seq, grad, result = prepare(data, shape, rows, start)
                lanes[i].extend(seq)
                features.append(grad)
                seats.append(data['seat'])
                start += len(grad)
                metrics[i] = result if metrics[i] is None else [a+b for a, b in zip(metrics[i], result)]
    return lanes, np.concatenate(features), np.concatenate(seats), metrics


def schedule(sequences, features, seats, seed):
    """Ordinary length-16 buckets, with joint choice denominator across seats."""
    from learning import batches
    rng = np.random.default_rng(seed)
    gradients = []
    for _ in range(2):
        for group in batches(sequences, 16, 1024, rng, bucket=True):
            ids = np.array([row[2] for seq, j in group for row in seq.rows[j:j+16] if row[2] >= 0],
                           dtype=int)
            gradients.append(np.stack([features[ids[seats[ids] == s]].sum(0) for s in (0, 1)])
                             / max(1, len(ids)))
    return np.stack(gradients)


def adam(gradients, gain, age):
    """FP32 ascent, zero moments with the inherited counter, report logit weights."""
    require(np.isfinite(gain) and gain > 0 and age >= 0 and len(gradients), 'Invalid AdamW setup')
    g = np.asarray(gradients, dtype=np.float32)*np.float32(gain)
    norm = np.sqrt(np.sum(g*g, axis=(-1, -2)))
    require(np.isfinite(norm).all(), 'Nonfinite gradient')
    g *= np.minimum(1., 1./(norm+1e-6))[..., None, None]
    w, m, v = [np.zeros_like(g[0]) for _ in range(3)]
    for step, grad in enumerate(g, age+1):
        m *= .9
        m += .1*grad
        v *= .999
        v += .001*grad*grad
        w *= 1.-RATE*.01
        w += (RATE/(1.-.9**step))*m/(np.sqrt(v)/np.sqrt(1.-.999**step)+1e-8)
        if step == age+1:
            first = w*gain
    return first, w*gain, norm


def report(age, gains):
    lanes, features, seats, metric = load()
    result = dict(rate=RATE, inherited_age=age, seeds=SEEDS)
    for label, sequences, test in (('fit0_test1', lanes[0], metric[1]), ('fit1_test0', lanes[1], metric[0]),
                                    ('pooled_scale_only', lanes[0]+lanes[1], [a+b for a, b in zip(*metric)])):
        gradients = np.stack([schedule(sequences, features, seats, seed) for seed in SEEDS], axis=1)
        row = result[label] = dict(steps=len(gradients), training_games=len(sequences)//2)
        for gain in gains:
            first, end, norm = adam(gradients, gain, age)
            row[str(gain)] = dict(gradient_norm_p50_p95_max=np.quantile(norm, [.5, .95, 1.]).tolist(),
                                  head_clip_fraction=float(np.mean(norm > 1.)))
            for s, side in enumerate(reply.SIDES):
                row[str(gain)][side] = dict(first=test[s].score(first[:, s]), end=test[s].score(end[:, s]))
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--age', type=int, default=10000)
    parser.add_argument('--gains', type=float, nargs='+', default=[.5, 1., 2., 4.])
    args = parser.parse_args()
    print(json.dumps(report(args.age, args.gains), allow_nan=False))
