"""E1057. Paired E1027 strength and exposure to the same identity matchup.

Run on the CPU operator from game/ with CUDA hidden, pinned Bun on PATH
and python -IB cache_strength.py. Add --mid SHA256 [--end SHA256] for
the corresponding complete through-N reports. Use --attempt E1027_ATTEMPT
to verify the published training markers too. No gameplay or model loads.
The exact development lists recur on fresh deals across both grids.
Intervals condition on these learners. Exposure varies by matchup, not
by training arm, so its association with progress is observational.
"""
import argparse
from collections import Counter
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import sys
import tarfile

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_registration
from checkpoint_window import regular, require
from credit_deficits import saved
from identity_transfer import won
from pooled_growth import FINAL, LANES, MID, ROUNDS, SIDES, TRANSFER, growth, panels, read
import registration_support as support


START = 'ecf53080a7008847d8659b23b4d184360035070c02e4ade93b944687a61f2f88'
PREVIOUS = '9c5707fbcad8a9613e86e4d87b4d2fde0f633f37ef420483185f25f74356aad6'
INPUTS = '55e47265be2d5354a4bd04939e3b50f6c98df53fb6a953c30eea7bea81538487'
FIELDS = {r: (i,) for i, r in enumerate(FINAL)} | {'transfer': (1, 2, 3), 'scripted': (1, 2)}
DRAWS = 4000
SEED = 1057


def schedules(field):
    """Use only the sealed registration table. Never regenerate deals."""
    with regular(field.plan.TARGET/'inputs.tar.gz').open('rb') as src:
        require(file_digest(src, 'sha256').hexdigest() == INPUTS, 'Unexpected E1027 package')
        src.seek(0)
        with tarfile.open(fileobj=src, mode='r|gz') as tar:
            for item in tar:
                if item.name == '.neural/bounded-ab-source/bench/rust/range.json':
                    require(item.isfile() and 0 < item.size <= 16 << 20, 'Bad schedule')
                    raw = tar.extractfile(item).read()
                    break
            else:
                raise ValueError('Missing schedule')
    require(sha256(raw).hexdigest() == cache_registration.TABLE, 'Changed E1027 schedule')
    table = json.loads(raw)
    rounds = table['registrations']
    require(len(rounds) == ROUNDS and all(len(r) == 432 for r in rounds), 'Incomplete E1027 schedule')
    return table['decks'], rounds


def checked(mid, end):
    """Re-read raw development scores, pinned panel identities and frozen controls."""
    require(mid or not end, 'Need the midpoint before the endpoint')
    field = panels.study(cache=True)
    previous = saved(panels.study(credit=True), ROUNDS, PREVIOUS)
    pins = {0: START}
    if mid:
        pins[MID] = mid
    if end:
        pins[ROUNDS] = end
    ages = list(pins)
    reports = [saved(field, t, pin) for t, pin in pins.items()]
    weights = field.root/'weights'
    if weights.is_dir() and not any(weights.iterdir()):
        from scored_history import PINS, archived
        proof, rows = archived(field, end or PINS[field.receipt][2], age=ages[-1])
    else:
        proof, rows = read(field, ages[-1], end)
    require(proof == reports[-1] and proof['reference'] == previous['reference'] == field.reference()
            and proof['linux_reference'] == previous['linux_reference'] == field.plan.REFERENCE
            and tuple(FINAL) == ('hard', *TRANSFER), 'Changed scoring evidence')
    for report in reports:
        require(all(report[k] == proof[k] for k in ('controls', 'reference', 'linux_reference'))
                and all(proof['panels'][j][key] == rec for j, group in report['panels'].items()
                        for key, rec in group.items())
                and all(proof['growth'][k] == v for k, v in report['growth'].items()),
                'Changed prefix or fixed controls')
    require(len({h for p in (proof, previous) for g in p['controls'].values() for h in g.values()}) == 16,
            'A control was reused between independent grids')
    require(json.loads(json.dumps(growth(rows, ages, proof['mean_gpu_hours_per_learner'], rule=field.rule)))
            == proof['growth'], 'Growth does not match individual results')
    origins = regular(field.plan.TARGET/'origins.json').read_bytes()
    require(sha256(origins).hexdigest() == field.rule.PARENTS, 'Changed E1027 origins')
    parents = json.loads(origins)['parents']
    learned = set()
    for name in field.rule.SEEDS:
        for i, lane in enumerate(LANES):
            origin = parents[name][lane]
            old = origin['job']
            require(origin['lane'] == i and origin['rate'] == field.rule.rate(name, i)
                    and rows[name][lane, 0]['sha'] == origin['checkpoint']
                    == previous['panels'][old][f'{lane}-{ROUNDS}']['sha'], 'Wrong E991 parent')
            for t in ages:
                key = rows[name][lane, t]['sha']
                require(key not in learned and key != field.plan.PAST_SHA, 'Repeated policy')
                learned.add(key)
    return field, rows, pins


def verify_training(attempt, field, rows):
    """Bind scored checkpoints to their original immutable commit markers."""
    from list_gradient import publication
    require(attempt.parent == field.plan.TARGET.absolute() and attempt.resolve(strict=True) == attempt,
            'Expected local E1027 attempt')
    jobs, course, scripts = field.results._inputs(attempt)
    for job in jobs:
        name = job['name']
        files, window, _ = publication(attempt, job)
        field.results._review(files, window, job, course, scripts)
        for (lane, age), entry in rows[name].items():
            pin = course.parents[name][lane]['checkpoint']
            if age:
                stem = f'{lane}/{age-1:04d}'
                marker = files[stem+'.ready.json']
                require(sha256(marker).hexdigest() == window['markers'][stem], 'Wrong update marker')
                pin = json.loads(marker)['files']['.pt']
            require(entry['sha'] == pin, 'Checkpoint differs from training publication')
        del files


def align(rows, ages, *, allow_caps=False):
    """One common order for both lanes, grids and seats, keyed by the physical pair."""
    data, keys = {s: [] for s in SIDES}, None
    for group in rows.values():
        for lane in LANES:
            stream = {s: [] for s in SIDES}
            for age in ages:
                games = group[lane, age]['games']
                lookup = {g.families: g for g in games}
                order = sorted(lookup)
                items = [(f, (lookup[f].identities, lookup[f].lists)) for f in order]
                require(len(order) == len(games) == 144 and support.digest(items) == support.GRID
                        and (allow_caps or not any(g.capped for g in games)), 'Different grid or capped game')
                if keys is None:
                    keys = items
                require(keys == items, 'Unmatched development lists')
                for side in SIDES:
                    stream[side].append([[[won(lookup[f], side, r, player) for r in FINAL]
                                          for player in ('net', 'hard')] for f in order])
            for side in SIDES:
                data[side].append(stream[side])
    return keys, {s: np.asarray(values, dtype=np.int32) for s, values in data.items()}


def exposure(keys, reference, pairs, decks, positions, close):
    """Count each ordinary training pair once, never replicate the shared schedule by lane."""
    counts = Counter((decks[a]['identity'], decks[b]['identity']) for a, b in positions)
    selected = {ids for _, (ids, _) in keys}
    obs = support.support(reference, pairs, decks, positions, close)
    require(obs['identity_positions'] == sum(counts[key] for key in selected), 'Exposure mismatch')
    values = np.array([counts[ids] for _, (ids, _) in keys])
    unique = [counts[key] for key in selected]
    return values, dict(obs, possible=len(selected), counts_min_median_max=np.quantile(unique, [0, .5, 1]).tolist())


def resample(keys, draws=DRAWS):
    """Jointly resample both grids and all rivals on a cell.

    Also reweight entire Corp and Runner families independently as a
    sensitivity analysis for generalization beyond the fixed 12 by 12.
    """
    rng = np.random.default_rng(SEED)
    n = len(keys)
    cells = rng.multinomial(n, np.full(n, 1./n), size=draws)
    crossed = np.ones_like(cells)
    for side in (0, 1):
        labels, ix = np.unique([family[side] for family, _ in keys], return_inverse=True)
        count = len(labels)
        crossed *= rng.multinomial(count, np.full(count, 1./count), size=draws)[:, ix]
    require(len({f for f, _ in keys}) == n and (crossed.sum(1) == n).all(), 'Incomplete family cross')
    return cells/n, crossed/n


def exposure_slopes(keys, counts, draws=DRAWS):
    """Coefficients per doubling of (1 + training count) after additive exact list effects.

    Residualize log exposure against both lists within each bootstrap
    sample. Group by identity pair since its physical count is common
    to all cell and seed repetitions. Analyze *changes* only.
    """
    x = np.log2(1.+np.asarray(counts))
    _, pairs = np.unique([ids for _, (ids, _) in keys], axis=0, return_inverse=True)
    n = int(pairs.max())+1
    rng = np.random.default_rng(SEED+1)
    weights = rng.multinomial(n, np.full(n, 1./n), size=draws)[:, pairs]
    indicators = []
    for j in (0, 1):
        _, index = np.unique([lists[j] for _, (_, lists) in keys], return_inverse=True)
        indicators.append(np.eye(index.max()+1)[index])
    controls = np.concatenate(indicators, axis=1)
    def coefficient(w):
        root = np.sqrt(w)
        fit = np.linalg.lstsq(controls*root[:, None], x*root, rcond=1e-9)[0]
        residual = x-controls@fit
        variance = (w*residual)@residual
        require(variance > 1e-12, 'Pair exposure is confounded with individual lists')
        return w*residual/variance
    return np.stack([coefficient(np.ones_like(x)), *map(coefficient, weights)])


def interval(center, draws):
    return [round(float(v), 4) for v in (center, *np.quantile(draws, [.025, .975]))]


def residual_sd(slopes):
    """Observed scale of pair-specific exposure in log2 units.

    The point coefficient vector is r/(r.T @ r) for residualized exposure
    r with mean zero. Invert its norm to recover the population RMS of r.
    """
    return float(1./(np.sqrt(slopes.shape[1])*np.linalg.norm(slopes[0])))


def strength(table, draws, slopes):
    # [learner, age, family cell, actor, opponent]. Two learners share a
    # deal grid, all four share the physical registration pair.
    require(table.ndim == 5 and table.shape[0] == 4 and table.shape[-2:] == (2, 4)
            and np.isin(table, [0, 1]).all(), 'Invalid strength table')
    actors = table[..., 0, :]
    controls = table[..., 1, :]
    require(np.array_equal(controls[::2], controls[1::2]) and (controls == controls[:, :1]).all(),
            'Different controls on the same opening')
    cells, crossed = draws
    result = {}
    for name, rivals in FIELDS.items():
        full = actors[..., list(rivals)]
        control = controls[::2, 0][..., list(rivals)]
        wins = full.sum(axis=(2, 3))
        gap = 100*(full[:, -1].mean((0, 2)) - control.mean((0, 2)))
        out = dict(wins=wins.sum(0).tolist(), games=int(full[:, 0].size), by_learner=wins.tolist(),
                   control=[int(control.sum()), int(control.size)],
                   gap_pp=interval(gap.mean(), cells@gap))
        if slopes is not None:
            require(full.shape[1] > 1, 'Need a paired change')
            delta = 100*(full[:, -1]-full[:, 0]).mean((0, 2))
            assoc = slopes@delta
            typical = assoc*residual_sd(slopes)
            out.update(change_pp=interval(delta.mean(), cells@delta),
                       crossed_pp=interval(delta.mean(), crossed@delta),
                       exposure_pp=interval(assoc[0], assoc[1:]),
                       exposure_one_sd_pp=interval(typical[0], typical[1:]),
                       by_grid=(wins[:, -1]-wins[:, 0]).reshape(2, 2).sum(1).tolist())
        result[name] = out
    return result


def report(mid=None, end=None, attempt=None):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Run on CPU only')
    field, rows, pins = checked(mid, end)
    if attempt is not None:
        verify_training(attempt.absolute(), field, rows)
    keys, arrays = align(rows, list(pins))
    draws = resample(keys)
    reference, pairs = support.development()
    decks, rounds = schedules(field)
    close = support.proximity(reference, decks)
    result = dict(pins=pins, learners=[(name, lane, seed) for name, seeds in field.rule.SEEDS.items()
                                      for lane, seed in zip(LANES, seeds, strict=True)])
    for i, age in enumerate(pins):
        stage = dict()
        slopes = None
        if age:
            positions = [pair for row in rounds[:age] for pair in row[:430]]
            counts, stage['support'] = exposure(keys, reference, pairs, decks, positions, close)
            slopes = exposure_slopes(keys, counts)
            sd, raw = residual_sd(slopes), float(np.log2(1.+counts).std())
            stage['support'].update(raw_sd_log2=raw, residual_sd_log2=sd, remaining_variance=(sd/raw)**2)
        for seat, table in arrays.items():
            stage[seat] = strength(table[:, :i+1], draws, slopes)
        result[age] = stage
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--mid', metavar='SHA256')
    parser.add_argument('--end', metavar='SHA256')
    parser.add_argument('--attempt', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.mid, args.end, args.attempt), allow_nan=False))
