"""Check if the Runner critic is noisier between choices in one turn.

Rows are the Runner's own voluntary choices, in order. Omit the initial
forecast from the comparison because it has no previous choice. Only the
pre-action forecasts enter the correction. Outcomes are scoring labels.
"""
import numpy as np


MOMENTS = ('n', 'v', 'v2', 'z', 'vz', 'd2', 'error_d')
WITHIN, BOUNDARY, OWN = range(3)
FIELDS = ('choices', *(f'{where}_{key}' for where in ('within', 'boundary', 'runner_start') for key in MOMENTS),
          'adv_sq', 'adv_error_sq', 'all_cross', 'all_sq', 'within_cross', 'within_sq')
DESIGN = dict(seat='runner', lanes=['A0', 'A1', 'B0', 'B1'], ordinary=430, columns=list(FIELDS),
              holdout='index % 3 == 0', bootstrap=4000, seed=1173, actor_decay=.8,
              correction='subtract 0.5 times voluntary forecast change within the same (turn,active)',
              primary='check Brier of energy-matched constant shrink minus within-turn shrink',
              controls=['ordinary', 'matched', 'fitted', 'affine'])


def _moments(v, z, d):
    return (len(v), v.sum(), v @ v, len(v)*z, z*v.sum(), d @ d, (v-z) @ d)


def summarize(values, outcome, turns):
    """Produce one float64 row per game. turns has columns (turn, active seat)."""
    v = np.asarray(values)
    u = np.asarray(turns)
    if (v.ndim != 1 or not len(v) or v.dtype.kind not in 'iuf' or not np.isfinite(v).all()
            or np.any(v < -1) or np.any(v > 1) or np.ndim(outcome) != 0
            or np.asarray(outcome).dtype.kind not in 'iuf' or outcome not in (-1, 1)
            or u.shape != (len(v), 2) or u.dtype.kind not in 'iu' or (u[:, 0] < 0).any()
            or (u[1:, 0] < u[:-1, 0]).any() or not np.isin(u[:, 1], [0, 1]).all()):
        raise ValueError('Invalid voluntary Runner trajectory')
    v = v.astype(np.float64)
    z = float(outcome)
    within = (u[1:] == u[:-1]).all(1)
    d = np.diff(v)
    groups = (within, ~within, ~within & (u[1:, 1] == 1))
    row = [len(v)]
    for keep in groups:
        row.extend(_moments(v[1:][keep], z, d[keep]))

    # An innovation d[j] enters earlier returns through V[j] with weights
    # .2, .16, ... . Keep the actor baseline V[i] and terminal sign fixed.
    # The accumulated effect at the final choice is exactly zero.
    ordinary = np.empty_like(v)
    correction = np.zeros((2, len(v)))
    cursor = z
    for i in range(len(v)-1, -1, -1):
        ordinary[i] = cursor-v[i]
        cursor = v[i]+.8*ordinary[i]
        if i:
            correction[0, i-1] = .2*d[i-1]+.8*correction[0, i]
            correction[1, i-1] = .2*d[i-1]*within[i-1]+.8*correction[1, i]
    error = ordinary-(z-v)
    row.extend((ordinary @ ordinary, error @ error))
    for change in correction:
        row.extend((error @ change, change @ change))
    return np.asarray(row, dtype=np.float64)


def _groups(s):
    return s[..., 1:-6].reshape(*s.shape[:-1], 3, len(MOMENTS))


def _fit(train):
    """Constrain the affine forecast to [-1,1] over the full value domain."""
    within, boundary, _ = _groups(train)
    n, v, vv, z, vz, dd, ed = within+boundary
    if min(n, dd, within[5], boundary[5]) <= 0:
        raise ValueError('No fit variation in one or both groups')
    # Feasible intercept and slope form a triangle. Compare its interior
    # optimum and the one-dimensional optima on all three edges.
    options = [(z/n, 0.)]
    var = vv-v*v/n
    if var > 0:
        slope = (vz-v*z/n)/var
        intercept = (z-slope*v)/n
        if 0 <= slope <= 1 and abs(intercept) <= 1-slope:
            options.append((intercept, slope))
    for sign in (-1., 1.):
        denom = vv-2*sign*v+n
        if denom > 0:
            slope = np.clip((vz-sign*(v+z)+n)/denom, 0., 1.)
            options.append((sign*(1-slope), slope))
    a, b = min(options, key=lambda ab: _sse(within+boundary, *ab))
    return dict(matched=float(.5*np.sqrt(within[5]/dd)), fitted=float(np.clip(ed/dd, 0., 1.)),
                affine=[float(a), float(b)])


def _sse(totals, a=0., b=1.):
    n, v, vv, z, vz, _, _ = totals
    return n*(1+a*a)+2*a*(b*v-z)+b*b*vv-2*b*vz


def _interval(values):
    if not np.isfinite(values).all():
        raise ValueError('Nonfinite bootstrap statistic')
    return dict(estimate=float(values[0]), ci95=np.quantile(values[1:], [.025, .975]).tolist())


def _calibration(stats):
    n, v, vv, z, vz, dd, ed = stats
    if (n <= 0).any():
        raise ValueError('No choices in turn stratum')
    centered = vv-v*v/n
    return dict(transitions=int(n[0]), brier=_interval(_sse(stats)/(4*n)),
                probability_bias=_interval((v-z)/(2*n)),
                forecast_slope=_interval((vz-v*z/n)/centered) if (centered > 0).all() else None,
                innovation_slope=_interval(1-ed/dd) if (dd > 0).all() else None)


def _score(data, controls):
    within, boundary, own = _groups(data).transpose(1, 2, 0)
    both = within+boundary
    n = both[0]
    if (n <= 0).any():
        raise ValueError('No transitions in evaluation sample')
    # Compute paired differences before dividing by the total decision count.
    # For q = v - k*d, SSE(v)-SSE(q) = 2*k*sum[(v-z)*d] - k^2*sum[d^2].
    def gain(k, group):
        return (2*k*group[6]-k*k*group[5])/(4*n)

    base = _sse(both)/(4*n)
    target = gain(.5, within)
    advantages = dict(ordinary=np.zeros_like(n), matched=gain(controls['matched'], both),
                      fitted=gain(controls['fitted'], both),
                      affine=base-_sse(both, *controls['affine'])/(4*n))
    count = data[:, 0]
    energy, error, ca, aa, cw, aw = data[:, -6:].T
    k = controls['matched']
    actor = dict(ordinary_mse=error/count, matched_mse=(error-2*k*ca+k*k*aa)/count,
                 within_mse=(error-cw+.25*aw)/count, ordinary_energy=energy/count,
                 within_change_energy=.25*aw/count, matched_change_energy=k*k*aa/count)
    return dict(choices=int(count[0]), primary=_interval(target-advantages['matched']),
                candidate_brier=_interval(base-target),
                improvement_vs={key: _interval(target-val) for key, val in advantages.items()},
                calibration={k: _calibration(stats) for k, stats in
                             [('within', within), ('boundary', boundary), ('runner_start', own)]},
                actor={key: _interval(val) for key, val in actor.items()})


def report(scores):
    """Train the controls once. Resample registrations jointly over all four policies."""
    x = np.asarray(scores)
    if x.shape != (4, 430, len(FIELDS)) or x.dtype != np.float64 or not np.isfinite(x).all():
        raise ValueError('Invalid per-game capture')
    moments = _groups(x)
    counts = moments[..., 0]
    if (np.any(counts < 0) or np.any(np.floor(counts) != counts)
            or np.any(counts[..., OWN] > counts[..., BOUNDARY])
            or np.any(counts[..., :2].sum(axis=-1) != x[..., 0]-1)
            or np.any(moments[..., [2, 5]] < 0) or np.any(x[..., [-6, -5, -3, -1]] < 0)):
        raise ValueError('Invalid transition accounting')
    check = np.arange(430) % 3 == 0
    training = x[:, ~check].sum(axis=(0, 1))
    controls = _fit(training)
    n = int(check.sum())
    rng = np.random.default_rng(DESIGN['seed'])
    draws = rng.multinomial(n, np.full(n, 1/n), size=DESIGN['bootstrap'])
    weights = np.vstack((np.ones(n), draws))
    held = x[:, check]
    overall = _score(weights @ held.sum(axis=0), controls)
    lanes = {name: _score(weights @ lane, controls)['primary']
             for name, lane in zip(DESIGN['lanes'], held, strict=True)}
    return dict(design=DESIGN, fit_registrations=430-n, check_registrations=n,
                fit_choices=int(training[0]), controls=controls, held=overall, by_lane=lanes)
