"""Does registration composition add information to the E492 identity forecast?

Run from game/ with NumPy and one BLAS thread:
    python -B bench/neural/registration_signal.py

Use only archived self-play. No policy scores, hidden labels, development
panels or confirmation games are inputs. Positive scores favor Corp.
"""
from dataclasses import dataclass
from functools import lru_cache
from hashlib import sha256
import json
import math
from pathlib import Path
import sys
from typing import NamedTuple

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pairing_probe as pairing
from pairing_probe import encode, require, signature


PENALTY = 1000.
FOLDS = 4
Deck = tuple[str, tuple[tuple[str, int], ...]]


class Game(NamedTuple):
    corp: Deck
    runner: Deck
    outcome: int
    rotation: int


def prior(rows):
    labels = [(c[0], r[0], 'corp' if y == 1 else 'runner') for c, r, y, _ in rows]
    return pairing.fit(labels), sum(g.outcome == 1 for g in rows) / len(rows)


def identity_score(ratings, rows):
    rates, base = ratings
    # An identity absent from a fitting fold gets its seat's mean.
    values = dict(rates)
    for corp, runner, _, _ in rows:
        values.setdefault(corp[0], base * 1e6)
        values.setdefault(runner[0], (1-base) * 1e6)
    odds = pairing.contrast(values, base)
    return np.array([math.tanh(.5 * odds(c[0], r[0])) for c, r, _, _ in rows])


@dataclass
class Strength:
    ratings: tuple
    intercept: float
    copies: dict
    adjustment: dict

    def predict(self, rows):
        def effect(deck):
            identity, cards = deck
            return sum(self.copies.get(k, 0.) * n for k, n in cards) - self.adjustment.get(identity, 0.)
        initial = identity_score(self.ratings, rows)
        delta = np.array([self.intercept + effect(c) - effect(r) for c, r, _, _ in rows])
        return initial, (initial + delta).clip(-1, 1)


def fit(rows, *, frozen=None):
    """Project signed copy counts off both identities, then fit the outcome residual.

    Build the vocabulary and both regressions from the specified training rows
    only. In the frozen comparison the caller supplies E492's full identity fit.
    """
    require(len(rows) and all(g.outcome in (-1, 1) for g in rows), 'Missing completed games')
    ratings = prior(rows) if frozen is None else frozen
    decks = {deck for row in rows for deck in row[:2]}
    ids = sorted({identity for identity, _ in decks})
    cards = sorted({k for _, copies in decks for k, _ in copies})
    prints = {k: i for i, k in enumerate(cards)}
    positions = {k: i for i, k in enumerate(ids)}
    z = np.zeros((len(rows), len(ids)))
    x = np.zeros((len(rows), len(cards)))
    for i, row in enumerate(rows):
        for sign, (identity, copies) in zip((1, -1), row[:2]):
            z[i, positions[identity]] = sign
            for k, n in copies:
                x[i, prints[k]] += sign * n
    # The two seat intercepts are dependent. Use the minimum-norm solution.
    projection = np.linalg.lstsq(z, x, rcond=None)[0]
    x -= z @ projection
    y = np.array([g.outcome for g in rows]) - identity_score(ratings, rows)
    mean = x.mean(0)
    x -= mean
    beta = np.linalg.solve(x.T @ x + PENALTY * np.eye(len(cards)), x.T @ (y - y.mean()))
    return Strength(ratings, float(y.mean() - mean @ beta), dict(zip(cards, beta)),
                    dict(zip(ids, projection @ beta)))


@lru_cache(maxsize=4096)
def fold(deck):
    return int.from_bytes(sha256(encode(deck)).digest()[:4], 'big') % FOLDS


def partition(train, test, index):
    """Test only when *both* registrations hash to the held-out fold."""
    require(0 <= index < FOLDS, 'Invalid fold')
    kept = [g for g in train if all(fold(d) != index for d in g[:2])]
    unseen = [g for g in test if all(fold(d) == index for d in g[:2])]
    known = {d for g in kept for d in g[:2]}
    require(kept and unseen and not any(d in known for g in unseen for d in g[:2]),
            'Missing or overlapping held-out registrations')
    return kept, unseen


def score(rows, before, after):
    # Condition on the fitted model and recorded policies. Keep the two
    # learners' copies of an entire rotation together in every resample.
    y = np.array([g.outcome for g in rows])
    require(len(rows) and before.shape == after.shape == y.shape and np.all(np.abs(before) <= 1)
            and np.all(np.abs(after) <= 1), 'Incomplete or invalid forecasts')
    old = ((before-y)*.5)**2
    new = ((after-y)*.5)**2
    _, group = np.unique([g.rotation for g in rows], return_inverse=True)
    costs = np.bincount(group, weights=new-old)
    sizes = np.bincount(group)
    draws = np.random.default_rng(497).integers(len(sizes), size=(2500, len(sizes)))
    change = costs[draws].sum(1) / sizes[draws].sum(1)
    return dict(games=len(rows), rotations=len(sizes), identity=float(old.mean()), cards=float(new.mean()),
                delta=float((new-old).mean()), paired95=np.quantile(change, [.025, .975]).tolist())


def withheld(train, test, ratings):
    rows, design, strict, frozen = [], [], [], []
    for i in range(FOLDS):
        base, unseen = partition(train, test, i)
        local = fit(base)
        rows.extend(unseen)
        strict.append(local.predict(unseen))
        frozen.append(fit(base, frozen=ratings).predict(unseen))
        missing = sum(any(d[0] not in local.adjustment for d in g[:2]) for g in unseen)
        design.append(dict(fold=i, train=len(base), test=len(unseen), absent_identity=missing))
    require(len(rows) == sum(fold(g.corp) == fold(g.runner) for g in test), 'Incomplete holdout')
    def pooled(pairs):
        return score(rows, *(np.concatenate(group) for group in zip(*pairs)))
    return dict(folds=design, refit_both=pooled(strict), frozen_identity=pooled(frozen))


def inputs(root, spec, expected):
    import heads_replicates as heads
    attempt, = (root/spec.root).glob('attempt-*')
    jobs, _ = heads.plan(attempt.parent, study=spec)
    require(heads.receipts(attempt/'campaign.log', attempt, study=spec) == expected,
            'Unexpected training archives')
    return attempt, jobs


def samples(attempt, job, spec, plan, archives, indices, *, paired=False):
    """Load only authenticated training rounds. Exclude the two fixed lessons."""
    import window_results as win
    name = job['name']
    files, hashes = win.heads.read_archive(attempt/(name+'.tar.gz'), job, archives[name],
                                           extended=True, curve=True)
    win.commitments(job, files, hashes, json.loads(files['window.json']))
    slots = (0, 1)
    if paired:
        import mix_results as mix
        treatment = plan.TREATMENT[name]
        slots = 1-treatment, treatment
        mix.training(files, slots[0], spec.rounds)
    result = []
    for slot in slots:
        lane = f'lane{slot}'
        label = f'{name}-{0 if paired else slot}'
        rounds = win.base.schedule(files[lane+'-workload.json'], label, plan, spec)
        games = []
        for i in indices:
            key = f'{lane}/{i:04d}'
            marker = json.loads(files[key+'.ready.json'])['files']
            require(all(marker[s] == hashes[key+s] for s in ('.json', '.audit.json', '.choices.json'))
                    and json.loads(files[key+'.json']) == rounds[i], 'Changed training evidence')
            checks = json.loads(files[key+'.audit.json'])['checked']
            for j, ((c, r), audit) in enumerate(zip(rounds[i]['pairs'], checks, strict=True)):
                require(audit['deal'] == j and audit['winner'] in pairing.SIDES, 'Unexpected outcome')
                if j < 430:
                    games.append(Game(signature(c), signature(r), 1 if audit['winner'] == 'corp' else -1, i))
        require(len(games) == len(indices)*430, 'Incomplete training sample')
        result.append(games)
    return result


def sensitivity(control, treatment, scores):
    """How often do the matched E465 policies disagree on who wins?"""
    require(len(scores) == len(control) == len(treatment)
            and all(c[:2] == t[:2] and c.rotation == t.rotation and (c.rotation or c.outcome == t.outcome)
                    for c, t in zip(control, treatment)), 'Changed pairing or shared opening')
    later = np.array([g.rotation > 0 for g in control])
    flipped = np.array([c.outcome != t.outcome for c, t in zip(control, treatment)])
    size = np.abs(scores)
    groups = {}
    for label, mask in [('low', size < .2), ('middle', (size >= .2) & (size < .6)), ('high', size >= .6)]:
        selected = mask & later
        groups[label] = dict(games=int(selected.sum()), flips=int(flipped[selected].sum()))
    return groups


def report(root):
    import window_results as win
    import window_plan
    import mix_results as mix
    spec = win.protocol()
    attempt, (a, b) = inputs(root, spec, pairing.ARCHIVES)
    train = sum(samples(attempt, a, spec, window_plan, pairing.ARCHIVES, range(16)), [])
    model = fit(train)
    require(sha256(encode(model.ratings[0], sort=True)).hexdigest() == pairing.RATINGS_SHA,
            'Changed E492 calibration')
    test = sum(samples(attempt, b, spec, window_plan, pairing.ARCHIVES, range(16, 40)), [])
    validation = score(test, *model.predict(test))
    folds = withheld(train, test, model.ratings)
    replication = {}
    spec = mix.protocol()
    attempt, jobs = inputs(root, spec, pairing.CONTROLS)
    for job in jobs:
        control, treatment = samples(attempt, job, spec, mix.plan, pairing.CONTROLS, range(40), paired=True)
        before, after = model.predict(control)
        replication[job['name']] = dict(ordinary=score(control, before, after),
                                        switches=sensitivity(control, treatment, after))
    return dict(fit_games=len(train), penalty=PENALTY, identities=len(model.adjustment), prints=len(model.copies),
                validation=validation, withheld=folds, replication=replication)


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural')), allow_nan=False, indent=2))
