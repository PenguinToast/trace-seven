"""Paired noise of two continuation samplers at identical training roots.

Columns A and B are the favorite and challenger. Include every scheduled
game, with identical outcomes in its two columns if it never reached the
decision. Suffix draws must be independent across samplers. The bootstrap
conditions on these policies and keeps a registration's four learners and
all its draws together. A smaller second moment measures quieter labels
only if each sampler preserves the two marginal laws.
"""
import numpy as np


SLOTS, REGISTRATIONS, REPS = 4, 430, 8000
ROOTS = SLOTS * REGISTRATIONS
FIELDS = ('a', 'b', 'gap', 'ms')


def _metrics(values):
    x = np.asarray(values)
    if (x.ndim != 3 or x.shape[1:] != (ROOTS, 2) or not len(x)
            or x.dtype.kind not in 'biuf' or not np.isfinite(x).all()
            or x.min() < 0 or x.max() > 1):
        raise ValueError('Expected draws of 1,720 paired scores in [0, 1]')
    a, b = x.astype(np.float64, copy=False).transpose(2, 0, 1)
    gap = a - b
    return np.stack((a, b, gap, gap**2), axis=-1)


def _means(x):
    return dict(zip(FIELDS, x.tolist(), strict=True))


def _summary(x):
    old, new = _means(x[:4]), _means(x[4:8])
    # Subtract the same estimate of squared conditional mean from both
    # second moments. Finite samples can give negative estimates.
    old['noise'] = old['ms'] - x[8].item()
    new['noise'] = new['ms'] - x[8].item()
    return dict(old=old, new=new, repeatable=x[8].item(),
                delta_ms=new['ms']-old['ms'], delta_gap=new['gap']-old['gap'])


def _estimate(samples):
    return dict(estimate=float(samples[0]), paired95=np.quantile(samples[1:], [.025, .975]).tolist())


def _ratio(numerator, denominator):
    # A ratio with a near-zero or negative reference noise is misleading.
    # Never divide by zero or exclude individual troublesome resamples.
    if denominator[0] <= 0 or np.quantile(denominator[1:], .025) <= 0:
        return dict(estimate=None, paired95=None)
    if (denominator[1:] <= 0).any():
        return dict(estimate=float(numerator[0]/denominator[0]), paired95=None)
    return _estimate(numerator/denominator)


def compare(index, old, new):
    """Compare the three archived draws with one or more fresh draws.

    All contrasts use new minus old in raw score units. A positive relative
    reduction means a smaller mean squared A-minus-B difference. The noise
    ratio uses new noise divided by old noise. The caller checks identities,
    interventions, draw independence and terminal audits before scoring.
    """
    index = np.asarray(index)
    if (index.shape != (ROOTS,) or index.dtype.kind not in 'iu'
            or not np.all(np.sort(index.reshape(SLOTS, REGISTRATIONS)) == np.arange(REGISTRATIONS))):
        raise ValueError('Each learner must cover all 430 registrations once')
    left, right = _metrics(old), _metrics(new)
    if len(left) != 3:
        raise ValueError('Expected three archived draws')
    x, y = left.mean(axis=0), right.mean(axis=0)
    # For each root this product averages every old × new draw pair.
    # The square of the pooled mean would also count within-draw noise.
    rows = np.column_stack((x, y, x[:, 2] * y[:, 2]))
    groups = np.zeros((REGISTRATIONS, rows.shape[1]))
    np.add.at(groups, index, rows)
    draws = np.random.default_rng(1323).multinomial(
        REGISTRATIONS, np.full(REGISTRATIONS, 1/REGISTRATIONS), size=REPS)
    # Row zero is the original sample. Fix the reduction order across hosts.
    samples = np.vstack((rows.mean(axis=0), np.einsum('ij,jk->ik', draws, groups)/ROOTS))
    before, after, signal = samples[:, 3], samples[:, 7], samples[:, 8]
    effects = {k: _estimate(samples[:, j+4]-samples[:, j]) for j,k in enumerate(FIELDS)}
    effects.update(relative_reduction=_ratio(before-after, before), repeatable=_estimate(signal),
                   old_noise=_estimate(before-signal), new_noise=_estimate(after-signal),
                   noise_ratio=_ratio(after-signal, before-signal))
    means = _summary(samples[0])
    return dict(roots=ROOTS, registrations=REGISTRATIONS, draws=dict(old=len(left), new=len(right)),
                old=means['old'], new=means['new'], effects=effects,
                by_draw=dict(old=[_means(r) for r in left.mean(axis=1)],
                             new=[_means(r) for r in right.mean(axis=1)]),
                by_slot=[_summary(r) for r in rows.reshape(SLOTS, REGISTRATIONS, -1).mean(axis=1)])
