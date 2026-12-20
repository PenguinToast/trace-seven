"""E865. Can opening forecast errors be corrected on new pairings?

Fit each seat on both streams of one origin in E851 rounds 40–55. Score
both streams of the other origin in rounds 56–79. Every model sees only
that seat's own opening value, the format and assigned registration
features. The primary comparison is full minus calibrated Brier on
pairings with neither list seen by the correction fit, pooled over the
two directions. The original E849 parents may know those lists.
"""
import numpy as np

from registration_signal import FOLDS, fold, require, signature


TRAIN, TEST, ORDINARY, STANDARD = 16, 24, 430, 161
DRAWS, SEED = 4000, 865
METHODS = ('raw', 'calibrated', 'identity', 'cards', 'full')
# Sum of squared probability errors, one row per game. Use the E492
# identity shrinkage count and the E500 copy penalty. Interaction prior
# SD .05 with outcome noise SD .5 gives (.5/.05)**2 = 100.
PENALTIES = dict(identity=20., cards=1000., interaction=100.)


def _grid(pairs):
    require(len(pairs) == TRAIN+TEST and all(len(row) == ORDINARY for row in pairs),
            'Wrong registration grid')
    keys = []
    for row in pairs:
        for j, pair in enumerate(row):
            require(len(pair) == 2 and all(d['format'] == ('standard' if j < STANDARD else 'open')
                                           for d in pair), 'Unexpected format or missing deck')
            keys.append(tuple(signature(deck) for deck in pair))
    require(len(set(keys)) == len(keys), 'Repeated physical pairing')
    return keys


def _split(keys, cut):
    """Hash physical lists without the format or serialization order."""
    folds = np.array([[fold(c), fold(r)] for c, r in keys])
    for index in range(FOLDS):
        fit = np.flatnonzero((folds[:cut] != index).all(1))
        hold = cut + np.flatnonzero((folds[cut:] == index).all(1))
        require(len(fit) and len(hold), 'Empty physical list split')
        yield fit, hold


def _design(keys, fit, hold):
    """Fit vocabulary on the training split only. Ignore unseen effects."""
    train = [keys[i] for i in fit]
    identities = sorted({d[0] for pair in train for d in pair})
    cards = sorted({k for pair in train for _, copies in pair for k, _ in copies})
    interactions = sorted({(c[0], r[0]) for c, r in train})
    ends = np.cumsum([2, len(identities), len(cards), len(interactions)])
    ids, prints, joint = [{k: i for i, k in enumerate(group, start)}
                          for group, start in zip((identities, cards, interactions), ends[:-1], strict=True)]
    penalty = np.repeat([0., PENALTIES['identity'], PENALTIES['cards'], PENALTIES['interaction']],
                        np.diff(ends, prepend=0))

    def matrix(indices):
        x = np.zeros((len(indices), ends[-1]))
        x[:, 0] = 1
        x[:, 1] = indices % ORDINARY >= STANDARD
        for row, index in zip(x, indices, strict=True):
            c, r = keys[index]
            for sign, (identity, copies) in ((1, c), (-1, r)):
                if identity in ids:
                    row[ids[identity]] += sign
                for card, n in copies:
                    if card in prints:
                        row[prints[card]] += sign*n
            pair = c[0], r[0]
            if pair in joint:
                row[joint[pair]] = 1
        return x

    return matrix(fit), matrix(hold), ends, penalty


def _predict(x, query, ends, penalty, wins, forecasts, points, *, own=False):
    """Joint ridge on y−p with an unpenalized intercept, format and p.

    The registration row is shared by both lanes. Form its Gram matrix
    once while retaining separate values and outcomes for the two games.
    The output direction is indexed by the training origin.
    """
    out = np.empty((len(query), 2, 2, 2, len(METHODS)))
    gram = np.empty((x.shape[1]+1,)*2)
    gram[1:, 1:] = 2*(x.T @ x)
    gram[1:, 1:][np.diag_indices(len(penalty))] += penalty
    for source in range(2):
        for seat in range(2):
            p = forecasts[:, source, :, seat]
            y = wins[:, source] - p
            target = points[:, source if own else 1-source, :, seat]
            out[:, source, :, seat, 0] = target
            gram[0, 0] = (p*p).sum()
            gram[0, 1:] = gram[1:, 0] = x.T @ p.sum(1)
            rhs = np.r_[(p*y).sum(), x.T @ y.sum(1)]
            for method, end in enumerate(ends, 1):
                cols = slice(0, end+1)
                beta = np.linalg.solve(gram[cols, cols], rhs[cols])
                adjusted = (1+beta[0])*target + (query[:, :end] @ beta[1:])[:, None]
                out[:, source, :, seat, method] = adjusted.clip(0, 1)
    require(np.isfinite(out).all(), 'Invalid opening correction')
    return out


def _score(weights, costs, counts, *, own=False):
    """Resample complete test rounds, preserving the actual number of held pairs."""
    denominator = weights @ counts
    require((denominator > 0).all(), 'Empty bootstrap sample')
    draws = np.einsum('dr,rism->dism', weights, costs)/denominator[:, None, None, None]

    def contrasts(values):
        def change(left, right):
            d = values[:, left]-values[:, right]
            return dict(estimate=float(d[0]), paired95=np.quantile(d[1:], [.025, .975]).tolist())
        return dict(brier=dict(zip(METHODS, values[0].tolist(), strict=True)),
                    full_minus_calibrated=change(4, 1), calibrated_minus_raw=change(1, 0),
                    identity_minus_calibrated=change(2, 1), cards_minus_identity=change(3, 2),
                    full_minus_cards=change(4, 3))

    directions = ('a_to_a', 'b_to_b') if own else ('a_to_b', 'b_to_a')
    return {seat: {'pooled': contrasts(draws[:, :, i].mean(1)),
                   **{label: contrasts(draws[:, j, i]) for j, label in enumerate(directions)}}
            for i, seat in enumerate(('corp', 'runner'))}


def summarize(wins, forecasts, pairs, *, own=False):
    """Use E864 arrays. The secondary own-origin check holds out the same rounds and lists."""
    y = np.asarray(wins, dtype=np.float64)
    p = np.asarray(forecasts, dtype=np.float64)
    require(y.shape == (TRAIN+TEST, ORDINARY, 4) and ((y == 0) | (y == 1)).all()
            and p.shape == y.shape+(2,) and ((0 <= p) & (p <= 1)).all(), 'Invalid games or forecasts')
    y = y.reshape(-1, 2, 2)
    p = p.reshape(-1, 2, 2, 2)
    keys = _grid(pairs)
    cut = TRAIN*ORDINARY
    weights = np.ones((DRAWS+1, TEST))
    weights[1:] = np.random.default_rng(SEED).multinomial(TEST, np.full(TEST, 1/TEST), size=DRAWS)

    def evaluate(splits):
        costs = np.zeros((TEST, 2, 2, len(METHODS)))
        counts = np.zeros(TEST, dtype=int)
        sizes = []
        for fit, hold in splits:
            values = _predict(*_design(keys, fit, hold), y[fit], p[fit], p[hold], own=own)
            target = y[hold] if own else y[hold, ::-1]
            errors = values-target[..., None, None]
            indices = (hold-cut)//ORDINARY
            np.add.at(costs, indices, (errors**2).mean(2))
            np.add.at(counts, indices, 1)
            sizes.append([len(fit), len(hold)])
        return dict(pairs=int(counts.sum()), games=4*int(counts.sum()), splits=sizes,
                    **_score(weights, costs, counts, own=own))

    return dict(seed=SEED, draws=DRAWS, penalties=PENALTIES.copy(), train_rounds=TRAIN, test_rounds=TEST,
                all=evaluate([(np.arange(cut), np.arange(cut, len(keys)))]),
                unseen=evaluate(_split(keys, cut)))
