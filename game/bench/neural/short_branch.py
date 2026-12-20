"""E754. Can a short alternative path remove action noise at low cost?

Run from game/ on one CPU thread using the pinned E581 branches and E510/516
score tables. No optional simulation and no gradient or policy changes.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import branch_credit as fork
from phase_signal import ORDERED, SIDES, SOURCES, advantage, load
from stream_fixture import require


DEPTHS = (1, 2, 4, 8)


def prefix(future, z, length):
    """Stop at the h-th future voluntary value, or earlier terminal result."""
    require(0 < length <= 32 and z in (-1, 1), 'Invalid prefix')
    value = future[length-1] if len(future) >= length else z
    for v in reversed(future[:length-1]):
        value = .2*v + .8*value
    return value


def energy(p, a, prefix_a):
    """Exact expectation over the move coin conditional on both continuations.

    The prefix baseline is a single scalar independent of which action was
    sampled. For a binary softmax this leaves the first-order expected score
    unchanged. It need not leave finite clipped PPO updates unchanged.
    """
    require(a.shape == prefix_a.shape == (len(p), 2, 2) and np.isfinite(a).all()
            and np.isfinite(prefix_a).all() and ((0 <= p) & (p <= 1)).all(), 'Invalid branches')
    w = p[:, None]
    first, second = prefix_a[:, :, 0], prefix_a[:, :, 1]
    # Only the favorite baseline can reuse the real path without also
    # branching on every observation. Break equal probabilities by index.
    favorite = np.where(w > .5, second, first)
    both = w*first + (1-w)*second
    results = {}
    for key, b in [('ordinary', 0.), ('favorite', favorite), ('both', both)]:
        g0, g1 = -w*(a[:, :, 0]-b), (1-w)*(a[:, :, 1]-b)
        target = w*(1-w)*(a[:, :, 1]-a[:, :, 0])
        require(np.allclose((1-w)*g0+w*g1, target, atol=1e-12), 'Changed expected gradient')
        results[key] = ((1-w)*g0**2 + w*g1**2).mean(1)
    return results


def paired(rows):
    group = {}
    ids = [group.setdefault(k, len(group)) for k, *_ in rows]
    n = len(group)
    p = np.array([r[2] for r in rows])
    v = np.array([r[3] for r in rows])[:, None, None]
    def credits(fn):
        y = [[fn(f, z) for f, z in zip(r[4], r[5], strict=True)] for r in rows]
        return np.array(y).reshape(-1, 2, 2)-v
    a = credits(lambda f, z: fork.targets(f, z)[0])
    weights = np.random.default_rng(754).multinomial(n, np.full(n, 1./n), size=4000)[:, ids]
    weights = np.vstack([np.ones(len(rows)), weights])
    rare = np.minimum(p, 1-p) < .1
    out = dict(roots=len(rows), registrations=n, rare=int(rare.sum()), depths={})
    for depth in DEPTHS:
        short = credits(lambda f, z: prefix(f, z, depth))
        energies = energy(p, a, short)
        denom = weights @ energies.pop('ordinary')
        require((denom > 0).all(), 'Missing bootstrap mass')
        results = {}
        for arm, value in energies.items():
            ratio = 100*(weights @ value)/denom
            results[arm] = [float(ratio[0]), *np.quantile(ratio[1:], [.025, .975]).tolist()]
        out['depths'][depth] = results
    return out


def work(rows, seat):
    """Estimate branch-only encoded rows from factual policy visits.

    If the favorite probability is f, add a favorite path with probability
    1-f. Observe its prefix only when it was played, so reweight by (1-f)/f.
    For both-move credit an actual nonfavorite also stands in for a branch
    with weight f/(1-f). At ties either designation has the same expected
    extra work under exchangeable moves, so split ties symmetrically.
    """
    idx = np.flatnonzero((rows[:, 1] == seat) & (rows[:, 2] > 1))
    active = rows[idx]
    z = active[0, 4]
    m, v, p = active[:, 2], active[:, 5], active[:, 6]
    require(z in (-1, 1) and (active[:, 4] == z).all() and ((0 <= p) & (p <= 1)).all(),
            'Malformed seat history')
    term = ((1-p)*advantage(v, z))**2
    binary = m == 2
    # E510 stored FP32 estimates of BF16 behavior probabilities. Avoid
    # the unstable inverse weight for rare forced alternatives. Measure
    # only the low-cost favorite path, and only on binary menus.
    ratio = (1-p)/np.maximum(p, .5) * binary
    ratio *= np.where(p == .5, .5, p > .5)
    lengths = []
    for h in DEPTHS:
        # Include forced rows and intervening opponent traffic, including
        # the future inference that provides the bootstrap. No input at EOS.
        stops = np.r_[idx, np.full(h, len(rows)-1, dtype=int)][h:]
        lengths.append((stops-idx) @ ratio)
    return np.array([len(rows), len(idx), binary.sum(), np.minimum(p, 1-p)[binary].sum(),
                     2*term[binary].sum(), term @ (m/(m-1)), 2*term.sum(), *lengths])


def workload(jobs):
    counts = load(Path('.neural/update-e510'), jobs, measure=work).sum((0, 1))
    out = {}
    for seat, row in zip(SIDES, counts, strict=True):
        n, voluntary, binary, extra, mass, lower, upper, *costs = row
        require(0 < mass <= lower <= upper and n >= voluntary >= binary >= extra >= 0, 'Bad coverage')
        out[seat] = dict(voluntary=int(voluntary), binary=int(binary), branches=extra,
                         energy_pct=[100*mass/upper, 100*mass/lower],
                         extra_pct={d: 100*s/n for d, s in zip(DEPTHS, costs, strict=True)})
    return out


def report():
    rows = list(fork.records())
    return dict(roots={seat: paired([r for r in rows if r[1] == seat]) for seat in SIDES},
                e510=workload(ORDERED), e516=workload(SOURCES['cloud-curve-e398']))


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
