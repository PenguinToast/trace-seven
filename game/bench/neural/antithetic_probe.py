"""E753. Can complementary draws at the same decision repay a second continuation?

From game/ run python -IB bench/neural/antithetic_probe.py on CPU.
Read only the pinned binary E581 continuations and E510/E516 tables.
All energies refer to individual pre-clipping logit scores. No actor,
simulator, optimizer, checkpoint generation or strength panel runs here.
"""
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import branch_credit as fork
from phase_signal import GAMES, ORDERED, SIDES, SOURCES, advantage, load
from stream_fixture import checked, require


BALANCED = .1
DRAWS = 4000
SKIPS = (4, 16, 32, 64)


def energy(p, a):
    """Twice each pair mean's second moment, so two continuations pay twice.

    a[root, continuation draw, index of forced move]. Pairing both coins
    with an independent draw of the future keeps their marginal laws.
    For a uniform U and 1-U, the Bernoulli covariance is -min(p,1-p)^2.
    The gain is relative to two independent coins on the SAME root.
    """
    require(p.ndim == 1 and a.shape == (len(p), 2, 2) and np.isfinite(a).all()
            and ((p >= 0) & (p <= 1)).all(), 'Expected both moves on two draws')
    prob = p[:, None]
    g0, g1 = -prob*a[:, :, 0], (1-prob)*a[:, :, 1]
    mean = (1-prob)*g0 + prob*g1
    one = ((1-prob)*g0**2 + prob*g1**2).mean(1)
    repeat = mean.prod(1)
    saved = np.minimum(p, 1-p)**2 * (g1-g0).prod(1)
    # Another two-branch estimator evaluates each move once. Preserve
    # the original weights, and average both cross-draw assignments.
    both = (1-prob)*g0 + prob*g1[:, ::-1]
    same_world_iid = one + repeat
    return dict(single=one, repeat=repeat, saved=saved, same_world_iid=same_world_iid,
                complementary=same_world_iid-saved, both_independent=2*(both**2).mean(1),
                both_shared=2*(mean**2).mean(1))


def lengths():
    """Cost proxy: complete encoded rows after the fork, excluding shared prefix."""
    manifest = fork.forks.manifest(fork.ROOT, fork.PIN)
    for lane in (0, 1):
        branches = []
        for draw, move in fork.forks.BRANCHES:
            name = f'{lane}-{draw}-{move}.json'
            branches.append(json.loads(checked(fork.ROOT/name, manifest['hashes'][name])))
        for i, first in enumerate(branches[0]['roots']):
            if first is not None:
                sizes = [len(b['choices'][i])-first['index']-1 for b in branches]
                require(min(sizes) >= 0, 'Missing root move')
                yield first['seat'], first['p'], np.asarray(sizes).reshape(2, 2)


def readout(rows):
    ids = {}
    groups = [ids.setdefault(r[0], len(ids)) for r, _ in rows]
    p = np.array([r[2] for r, _ in rows])
    v = np.array([r[3] for r, _ in rows])
    a = np.array([[fork.targets(values, z)[0] for values, z in zip(r[4], r[5], strict=True)]
                  for r, _ in rows]).reshape(-1, 2, 2) - v[:, None, None]
    sizes = np.stack([n for _, n in rows]).mean(1)
    pairs = energy(p, a)
    balanced = np.minimum(p, 1-p) >= BALANCED
    draws = np.random.default_rng(753).multinomial(len(ids), np.full(len(ids), 1./len(ids)), size=DRAWS)
    weights = np.vstack([np.ones(len(ids)), draws])[:, groups]

    def percent(numerator, denominator):
        base = weights @ denominator
        require(base.min() > 0, 'Missing bootstrap mass')
        ratio = 100*(weights @ numerator)/base
        return [float(ratio[0]), *np.quantile(ratio[1:], [.025, .975]).tolist()]

    one = pairs['single']
    # 100 is the single-continuation energy index. Repeating a root
    # changes the cross term even with independent action coins. This
    # uncentered index is not a variance estimate across different roots.
    index = {key: percent(pairs[key], one) for key in
             ('same_world_iid', 'complementary', 'both_independent', 'both_shared')}
    expected = (1-p)*sizes[:, 0] + p*sizes[:, 1]
    return dict(roots=len(rows), registrations=len(ids), balanced=int(balanced.sum()),
                mean_single_energy=float(one.mean()), cost_index_pct=index,
                saved_pct=percent(pairs['saved'], one),
                same_world_reduction_pct=percent(pairs['saved'], pairs['same_world_iid']),
                outside_balanced_pct=percent(pairs['saved']*~balanced, one),
                repeated_root_cost_pct=percent(pairs['repeat'], one),
                iid_pair_suffix_rows=float(2*expected.sum()), both_suffix_rows=float(sizes.sum()),
                both_relative_rows_pct=percent(sizes.sum(1), 2*expected))


def coverage(rows, seat):
    """Per game, bound the binary contribution to total logit energy.

    Conditional on a root, saved <= min(p,1-p)/max(p,1-p) * E[g^2]
    by bounding the persistent coin variance by the total second moment.
    Only the selected probability survives on these tapes. The norm of
    the full (one-hot minus policy) vector squared is between m/(m-1)
    and 2 times (1-p_selected)^2. Both bounds coincide for binary menus.
    """
    indices = np.flatnonzero((rows[:, 1] == seat) & (rows[:, 2] > 1))
    active = rows[indices]
    require(len(active) and active[0, 4] in (-1, 1) and (active[:, 4] == active[0, 4]).all(),
            'Invalid voluntary trajectory')
    m, v, p = active[:, 2], active[:, 5], active[:, 6]
    require(((p >= 0) & (p <= 1)).all() and (np.abs(v) <= 1).all(), 'Invalid policy or value')
    a = advantage(v, active[0, 4]).astype(np.float32).astype(float)
    mass = ((1-p)*a)**2
    small = np.minimum(p, 1-p)
    binary = m == 2
    balanced = binary & (small >= BALANCED)
    bound = 2*mass*small/(1-small)
    # Pick one root for this seat per game. Average over E581's four
    # skip assignments, counting a miss as zero. A second continuation
    # would have its own length. These are the original suffix lengths.
    candidates = np.flatnonzero(binary)
    offsets = np.searchsorted(candidates, SKIPS)
    roots = candidates[offsets[offsets < len(candidates)]]
    reach = np.array([len(roots), 2*mass[roots].sum(), bound[roots].sum(),
                      (len(rows)-indices[roots]-1).sum()])/len(SKIPS)
    return np.array([len(m), binary.sum(), balanced.sum(), mass @ (m/(m-1)), 2*mass.sum(),
                     2*mass[balanced].sum(), bound[balanced].sum(), bound[binary].sum(),
                     len(rows), *reach])


def field(jobs):
    # Plug-in estimates on historical samples, not deterministic bounds on
    # fresh games or sums of gradients in the shared model parameters.
    scores = load(Path('.neural/update-e510'), jobs, measure=coverage)
    require(scores.shape == (4, GAMES, 2, 13), 'Incomplete recorded lanes')
    result = {}
    for side, row in zip(SIDES, scores.sum((0, 1)), strict=True):
        n, two, balanced, lower, upper, mass, selected, all_two, steps, hits, root, cap, suffix = row
        require(0 < selected <= all_two <= lower <= upper and selected <= mass, 'Invalid mass')
        result[side] = dict(voluntary=int(n), binary=int(two), balanced=int(balanced),
                            frequency_pct=100*balanced/n,
                            balanced_energy_pct=[100*mass/upper, 100*mass/lower],
                            balanced_ceiling_pct=100*selected/lower, binary_ceiling_pct=100*all_two/lower,
                            one_root=dict(hit_pct=100*hits/(4*GAMES),
                                          energy_pct=[100*root/upper, 100*root/lower],
                                          complementary_ceiling_pct=100*cap/lower,
                                          original_suffix_pct=100*suffix/steps))
    return result


def report():
    seats = {side: [] for side in SIDES}
    for row, (side, p, counts) in zip(fork.records(), lengths(), strict=True):
        require((row[1], row[2]) == (side, p), 'Misaligned branch counts')
        seats[side].append((row, counts))
    return dict(e581={side: readout(rows) for side, rows in seats.items()},
                e510=field(ORDERED), e516=field(SOURCES['cloud-curve-e398']))


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
