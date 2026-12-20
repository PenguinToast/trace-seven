"""E732. Static offer-based exploration on the frozen E700 training paths.

From game/ run python -IB bench/neural/reach_exploration.py with Bun on PATH.
First use verifies the E686 TS replays and caches only the legal menu tables.
Later calls recheck training inputs and use the pinned cache without replay.
No new games, outcome labels or development data enter these calculations.
"""
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys

if __name__ == '__main__':
    os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    for key in ('OMP_NUM_THREADS', 'MKL_NUM_THREADS', 'OPENBLAS_NUM_THREADS'):
        os.environ[key] = '1'
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from continued_source import ROOT
from stream_fixture import require


CACHE = Path('.neural/reach-e732/menus.npz')
CARDS = '3c33cbd9d8f2a449aebe5d5b343002540a3ad641794e45cd9996d2c1db5fafa1'
DENSE = '2f0edfe8ec1969bcaf911ebe626c3698e6f8f584b8f8e07a009657d2ba4a03f2'
TAPES = dict(a='bdcedebfd799d2d9f097c4586ad5c52b71c02abe665a82fd8f9fa7c1272c29aa',
             b='2214134bcdc69d5154547ee6e51ee576470517e01280743dd266b7d64ed502c8')
WEIGHTS = dict(a='ace39879b1ab27f7eab5af29ec084e6026fe3431ae10af3db8c4488991d00cc0',
               b='8422969c5c2352d56b80fb243c7d1be13ef7f5bff27306258ccd422fdc85a8dc')
SLOTS = list(range(0, 430, 19))
PIN = '8f0470baa1e1a95d076b7ea940e08c2ce80dc667f00ff760d97b94136995b720'
PLAY = 4
# E700 at ±.5, nats per voluntary menu. Match separately on each archive.
TARGET = .007670


def training():
    def read(path, digest):
        data = (Path('.neural') / path).read_bytes()
        require(sha256(data).hexdigest() == digest, 'Different training exposure source')
        return json.loads(data)

    cards = sorted(read('coverage-e652/cards.json', CARDS))
    # E652 split shares every workload and both initial action tapes with
    # E656 dense. Use only the latter to count title-games once.
    counts = read('temperature-e656/dense.json', DENSE)['all']
    ids = [row[0] for row in cards]
    require(len(set(ids)) == len(ids) and counts['games'] == 2592, 'Unexpected coverage')
    offers = np.zeros(len(ids)+1)
    selected = np.zeros_like(offers)
    runner = np.zeros_like(offers, dtype=bool)
    for i, (key, _, kind, side, _) in enumerate(cards, 1):
        if kind != 'identity' and side == 'runner':
            runner[i] = True
            record = counts['designs'][key]
            offers[i], selected[i] = record['offered'], record['selected']
            require(0 <= selected[i] <= offers[i] <= counts['games'], 'Bad game counts')
    return ids, runner, offers, selected


def inputs():
    for arm in 'ab':
        root = ROOT / (arm+'-graph')
        h = sha256()
        for suffix in ('.json', '.choices.json', '.audit.json'):
            h.update((root / ('0023'+suffix)).read_bytes())
        require(h.hexdigest() == TAPES[arm] and
                sha256((root/'0022.pt').read_bytes()).hexdigest() == WEIGHTS[arm],
                'Different E686 training tape or pre-update policy')


def archive(ids):
    import print_exploration as probe
    probe.torch.set_num_threads(1)
    probe.torch.set_num_interop_threads(1)
    probe.torch.use_deterministic_algorithms(True)
    require(probe.SLOTS == SLOTS, 'Different training slots')
    # collect checks the TS digest of each complete game, the combined
    # observation digest and both parent weights before returning.
    games = probe.collect(ids)
    rows = [row for game in games for row in game]
    buf = BytesIO()
    np.savez_compressed(buf, sizes=np.array([len(g) for g in games], dtype='<i4'),
                        lengths=np.array([len(row[0]) for row in rows], dtype='<i4'),
                        main=np.array([row[3] for row in rows], dtype=bool),
                        ids=np.concatenate([row[0] for row in rows]).astype('<i4'),
                        kinds=np.concatenate([row[1] for row in rows]).astype('<i4'),
                        p=np.concatenate([row[2] for row in rows]).astype('<f8'))
    return buf.getvalue()


def menus(ids):
    inputs()
    require(not CACHE.is_symlink(), 'Unexpected cache link')
    cold = not CACHE.exists()
    raw = archive(ids) if cold else CACHE.read_bytes()
    require(sha256(raw).hexdigest() == PIN, 'Different E732 legal menus')
    with np.load(BytesIO(raw), allow_pickle=False) as z:
        table = dict(z)
    n = table['lengths']
    require(len(table['sizes']) == 46 and table['sizes'].sum() == len(n) == 14311 and
            table['main'].sum() == 2563 and (n > 1).all() and
            len(table['p']) == n.sum() == len(table['ids']) == len(table['kinds']) and
            ((table['ids'] >= 0) & (table['ids'] <= len(ids))).all() and
            (table['p'] > 0).all() and
            np.allclose(np.add.reduceat(table['p'], np.r_[0, n.cumsum()[:-1]]), 1., rtol=0, atol=1e-12),
            'Incomplete frozen menus')
    if cold:
        CACHE.parent.mkdir(exist_ok=True)
        with CACHE.open('xb') as f:
            f.write(raw)
        require(CACHE.read_bytes() == raw, 'Incomplete E732 cache')
    return table


def centered(offers, selected):
    """Ten pseudo-games at the pooled rate shrink rare designs to neutrality."""
    mean = selected.sum()/offers.sum()
    return np.log(mean * (offers+10) / (selected+10*mean))


def match(row, p, direction, target, maximum, *, cap=None):
    """Fit one deterministic strength to clean-to-tilted KL, without labels."""
    menus = int(row[-1]) + 1

    def at(strength):
        offset = direction*strength
        if cap is not None:
            offset = np.clip(offset, -cap, cap)
        mass = p * np.exp(offset)
        z = np.bincount(row, mass)
        kl = (np.log(z).sum() - p @ offset)/menus
        return mass/z[row], float(kl)

    lo, hi = 0., maximum
    require(at(hi)[1] >= target, 'Insufficient KL support')
    for _ in range(44):
        middle = (lo + hi)/2
        if at(middle)[1] < target:
            lo = middle
        else:
            hi = middle
    q, kl = at(hi)
    require(abs(kl-target) < 1e-10, 'Mismatched KL')
    return q, kl, hi


def measure(game, row, ids, play, low, p, q):
    """Combine copies/targets inside a menu *before* combining visits.

    Repeated visits use independent categorical draws on the original path.
    'Unlikely' uses the base probability of this design in this context,
    a risk proxy only. No card utility or result enters the calculation.
    """
    menus, index = np.unique(np.stack((row[play], ids[play]), axis=1),
                             axis=0, return_inverse=True)
    base = np.bincount(index.ravel(), p[play])
    mass = np.bincount(index.ravel(), q[play])
    key = np.stack((game[menus[:, 0]], menus[:, 1]), axis=1)
    pairs, visit = np.unique(key, axis=0, return_inverse=True)
    miss = np.ones(len(pairs))
    np.multiply.at(miss, visit.ravel(), 1 - mass)
    hit = 1 - miss
    rare = low[pairs[:, 1]]
    require(np.all((hit >= -1e-12) & (hit <= 1+1e-12)), 'Invalid title probability')
    extra = np.maximum(mass-base, 0.)
    totals = dict(offered_pairs=len(pairs), low_pairs=int(rare.sum()),
                  all_reach=float(hit.sum()), low_reach=float(hit[rare].sum()),
                  other_reach=float(hit[~rare].sum()), selections=float(mass.sum()),
                  added_mass=float(extra.sum()),
                  added_below_one_percent=float(extra[base < .01].sum()),
                  added_below_one_per_mille=float(extra[base < .001].sum()))
    by_slot = np.bincount(pairs[rare, 0], hit[rare], minlength=len(SLOTS))
    return totals, by_slot


def experiment(table, runner, offers, selected):
    scale = centered(offers, selected)
    low = (offers >= 100) & (selected < 10)
    require((int(runner.sum()), int(low.sum()), offers[low].sum(), selected[low].sum())
            == (251, 28, 6057, 111), 'Different training cohort')
    report = dict(cache_sha256=PIN, training_sha256=DENSE, archived_games=46,
                  new_games=0, runner_frames=15810, voluntary=14311, main=2563,
                  target_kl=TARGET, low_titles=int(low.sum()), arms={})
    # Keep all visits in a given slot together in paired differences.
    draws = np.random.default_rng(732).integers(len(SLOTS), size=(4000, len(SLOTS)))
    first = 0
    for arm, sizes in zip('ab', np.split(table['sizes'], 2), strict=True):
        last = first+sizes.sum()
        start, end = table['lengths'][:first].sum(), table['lengths'][:last].sum()
        ids, kinds, p = (table[k][start:end] for k in ('ids', 'kinds', 'p'))
        game = np.repeat(np.arange(len(sizes)), sizes)
        row = np.repeat(np.arange(len(game)), table['lengths'][first:last])
        play = (kinds == PLAY) & table['main'][first:last][row]
        require(runner[ids[play]].all(), 'Non-Runner print on play')
        eligible = np.bincount(row[play], minlength=len(game)) > 0
        first = last
        stats, hits = {}, {}
        # All arms affect exactly the same set of main menus. The common
        # play offset checks how much breadth simply playing more buys.
        for name, direction, high, cap in (
                ('ordinary', None, 0., None),
                ('temperature', -np.log(p)*eligible[row], 1., None),
                ('common_play', play.astype(float), 3., None),
                ('offer', scale[ids]*play, 3., np.log(32.))):
            q, kl, strength = ((p, 0., 0.) if direction is None else
                               match(row, p, direction, TARGET, high, cap=cap))
            results, hits[name] = measure(game, row, ids, play, low, p, q)
            stats[name] = dict(kl=kl, strength=strength, **results)
        differences = {}
        for name in ('ordinary', 'temperature', 'common_play'):
            delta = hits['offer'] - hits[name]
            differences[name] = dict(gain=float(delta.sum()),
                                     paired95=np.quantile(delta[draws].sum(1), [.025, .975]).tolist())
        report['arms'][arm] = dict(voluntary=len(game), play_menus=int(eligible.sum()),
                                   methods=stats, low_reach_vs=differences)
    return report


if __name__ == '__main__':
    ids, runner, offers, selected = training()
    print(json.dumps(experiment(menus(ids), runner, offers, selected), indent=2, allow_nan=False))
