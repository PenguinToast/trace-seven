"""Rehearse E500 registration matching on the complete E449 B workloads.

Run python -B bench/neural/registration_pairing.py from game/ with one
BLAS thread. Only the first 16 rotations of E449 A supply outcomes.
The forecasts compare schedules, including ones that were never played.
"""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pairing_probe as pairing
from pairing_probe import encode, require, signature


SCORES_SHA = '270cc4e100524e07e25a1cf64c52b0f365fdb8b1cad1bef7fe6887488d993f8f'


def strengths(model, decks):
    """Signed own-seat strength vs an average opponent, in millionths.

    At the opposing seat's mean rating the pooled logit cancels. The
    identity term is 2p-1. Add the within-identity E500 effect. The common
    intercept and opponent's constant effect don't affect a ranking.
    """
    result = {}
    for identity, cards in decks:
        effect = sum(n * model.copies[k] for k, n in cards) - model.adjustment[identity]
        result[identity, cards] = 2 * model.ratings[0][identity] - 1_000_000 + round(1e6 * effect)
    return result


def family(corp, runner):
    return corp['format'], corp['identity'], runner['identity']


def protect(rounds, ranks):
    """Keep one original game of every identity pairing within each format.

    Prefer the unchanged random half and opening. If every example would
    be eligible, pin the first. Use the same pins for both matched arms.
    """
    seen, first = set(), {}
    for i, (row, groups) in enumerate(zip(rounds, ranks, strict=True)):
        allowed = {j for corps, _ in groups for j in corps}
        for j, pair in enumerate(row['pairs'][:430]):
            key = family(*pair)
            if j in allowed:
                first.setdefault(key, (i, j))
            else:
                seen.add(key)
    return {first[key] for key in first.keys() - seen}


def candidates(raw, ratings, scores):
    """Produce the published E492 reference and two family-preserving arms.

    Pass the full canonical workload before slicing or resuming. The
    schedule generator itself requires only pinned integer tables.
    """
    require(sha256(encode(sorted(scores.items()))).hexdigest() == SCORES_SHA, 'Changed E500 strengths')
    reference = pairing.transform(raw, ratings)  # Also checks canonical bytes, coverage and ratings.
    rounds = json.loads(raw)['rounds']
    ranks = [list(pairing.ranked_slots(row['seed'], row['pairs'], ratings)) if i else []
             for i, row in enumerate(rounds)]
    fixed = protect(rounds, ranks)
    original = {(signature(c), signature(r)) for row in rounds for c, r in row['pairs'][:430]}
    require({deck for pair in original for deck in pair} == scores.keys(), 'Changed registration roster')

    def build(use_cards):
        reserved = original.copy()
        result = []
        for i, (row, groups) in enumerate(zip(rounds, ranks, strict=True)):
            pairs = row['pairs']

            def order(indices, side):
                selected = [j for j in indices if (i, j) not in fixed]
                if use_cards:
                    # Stable sort keeps the E492 ordering for equal strengths.
                    selected.sort(key=lambda j: scores[signature(pairs[j][side])])
                return selected

            ordered = [(order(c, 0), order(r, 1)) for c, r in groups]
            result.append(dict(row, pairs=pairing.pairings(ordered, pairs, reserved)))
        return encode(dict(rounds=result)) + b'\n'

    return dict(original=raw, e492=reference, identity=build(False), cards=build(True)), fixed


def check(original, changed, ratings, fixed):
    """Audit changes against the input, separately from the swap procedure."""
    existing = {(signature(c), signature(r)) for row in original for c, r in row['pairs'][:430]}
    added = set()
    for i, (before, after) in enumerate(zip(original, changed, strict=True)):
        old, new = before['pairs'], after['pairs']
        groups = pairing.ranked_slots(before['seed'], old, ratings) if i else []
        allowed = {j for indices, _ in groups for j in indices if (i, j) not in fixed}
        require(dict(after, pairs=old) == before and [c for c, r in old] == [c for c, r in new]
                and Counter((pairing.POOL[j], encode(old[j][1])) for j in allowed)
                == Counter((pairing.POOL[j], encode(new[j][1])) for j in allowed),
                'Changed rotation or registration frequencies')
        for j, (prior, current) in enumerate(zip(old, new, strict=True)):
            if prior != current:
                key = tuple(map(signature, current))
                require(j in allowed and key not in existing and key not in added,
                        'Changed fixed slot or repeated matchup')
                added.add(key)
    return len(added)


def closeness(margin):
    """Use the full E500 pair forecast in every arm, never the sorting keys."""
    import numpy as np
    gap = np.abs(margin)
    return dict(games=len(gap), mean_distance_pp=float(50 * gap.mean()),
                corp_forecast=float((1 + margin.mean()) / 2),
                inside_40_60=int((gap < .2).sum()), outside_20_80=int((gap > .6).sum()))


def compare(raw, model, scores, fitted_pairs):
    import numpy as np
    ratings = model.ratings[0]
    schedules, fixed = candidates(raw, ratings, scores)
    source = json.loads(raw)['rounds']
    families = {family(*pair) for row in source for pair in row['pairs'][:430]}
    stats, forecasts = {}, {}
    # The same rosters recur across E449 A and B. Also compare a common
    # late slice excluding a slot if ANY arm uses a pair from the fit.
    withheld = np.repeat(np.arange(len(source)) >= 16, 430)
    for name, blob in schedules.items():
        rounds = json.loads(blob)['rounds']
        protected = name in ('identity', 'cards')
        moved = check(source, rounds, ratings, fixed if protected else set())
        actual = {family(*pair) for row in rounds for pair in row['pairs'][:430]}
        require(not protected or families <= actual, 'Lost an original identity pairing')
        pairs = [(signature(c), signature(r)) for row in rounds for c, r in row['pairs'][:430]]
        seen = np.array([pair in fitted_pairs for pair in pairs])
        withheld &= ~seen
        forecast = model.predict([(c, r, None, None) for c, r in pairs])[1]
        forecasts[name] = forecast
        stats[name] = dict(sha256=sha256(blob).hexdigest(), moved=moved, exact_pairs=len(set(pairs)),
                           identity_pairs_by_format=len(actual), missing=len(families - actual),
                           deck_opposing_id=[len({(p[i], p[1-i][0]) for p in pairs}) for i in (0, 1)],
                           fit_pair_games=int(seen.sum()), full=closeness(forecast))
    require(withheld.any(), 'No common late sample')
    for name, forecast in forecasts.items():
        stats[name]['common_late'] = closeness(forecast[withheld])
    return dict(extra_fixed=len(fixed), arms=stats)


def report(root):
    import registration_signal as signal
    import window_plan
    import window_results as win
    spec = win.protocol()
    attempt, (a, b) = signal.inputs(root, spec, pairing.ARCHIVES)
    train = sum(signal.samples(attempt, a, spec, window_plan, pairing.ARCHIVES, range(16)), [])
    model = signal.fit(train)
    fitted_pairs = {g[:2] for g in train}
    scores = strengths(model, {deck for pair in fitted_pairs for deck in pair})
    # Empty indices authenticate the B workloads without parsing B game outcomes.
    results = {}
    for seed, _, raw in pairing.training(attempt, b, spec, (), plan=window_plan, archives=pairing.ARCHIVES):
        results[seed] = compare(raw, model, scores, fitted_pairs)
    require(len(train) == 13760 and len(results) == 2, 'Incomplete E449 workload')
    return dict(fit_games=len(train), fit_pairs=len(fitted_pairs), registrations=len(scores),
                scores_sha256=SCORES_SHA, schedules=results)


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural')), allow_nan=False, indent=2))
