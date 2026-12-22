"""E1279. Which adjacent Runner openings retain direct advantage from the next one?

Run from operator game/ after opening_credit.py capture for all four learners.
The proposed coefficients change only the multiplier in this diagnostic.
Both projections use the same saved ordinary next-opening advantage.
"""
from hashlib import sha256
from io import BytesIO
import json
from math import exp, log
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from opening_credit import ACTOR, MAIN, ORDINARY, VALUE, destination


PINS = (
    '22a8a04c258be9525c2f5b07d9e44b9eb4b5373a805088f70a37da2ba43e8aa9',
    'ca26d5e2240e5ec4eb9eb090893b62fb71ed8c49675f826a2dfa2222786fb968',
    '9cc087da377755e922c66fe67740f9ffa4e8cda47252ad4460ae62040afe0e60',
    '24496812b03b78eca71fa47a5ec86110e9bc31cac1210c4771ad97d7ca347e29',
)
DRAWS = 4000
SEED = 1279
# At .8 per voluntary menu, three nonmain menus retain at least half
# the multiplier with no intervening nonmain choices. Four do not.
SHORT = 3


def links(game):
    """Count voluntary menus in [i,j). Both endpoints are main, so (i,j] gives the same counts."""
    main = np.flatnonzero(game[:, 2] == MAIN)
    rounds, first = np.unique(game[main, 1], return_index=True)
    for h in np.flatnonzero(np.diff(rounds) == 1):
        i, j = main[first[h:h+2]]
        m, other, reactive = np.bincount(game[i:j, 2].astype(int), minlength=3)
        require(m == first[h+1]-first[h] and m+other+reactive == j-i, 'Wrong delay partition')
        yield m, other, reactive, abs(float(game[j, 4]))


def captures():
    rows = []
    for slot, pin in enumerate(PINS):
        raw = regular(destination(slot).absolute()).read_bytes()
        require(sha256(raw).hexdigest() == pin, 'Changed E1279 capture')
        with np.load(BytesIO(raw), allow_pickle=False) as db:
            lengths, data = db['lengths'], db['data']
        require(len(lengths) == ORDINARY and lengths.sum() == len(data), 'Incomplete seat histories')
        for index, game in enumerate(np.split(data, lengths.cumsum()[:-1])):
            rows.extend((slot, index, *link) for link in links(game))
    return np.asarray(rows)


def calibrate(main, nonmain):
    """Equal total log attenuation over the full set of links, using counts only."""
    require(main > 0 and nonmain >= 0, 'Missing main steps or negative delay')
    return exp(((main+nonmain)*log(ACTOR) - nonmain*log(VALUE))/main)


def summarize(rows, main_decay, sample):
    lane, index, m, own, reactive, source = rows.T
    p = own+reactive
    d = m+p
    short = p <= SHORT
    index = index.astype(int)

    def pool(values):
        # Keep all four learners and every opening of each registration together.
        by_id = np.bincount(index, weights=values, minlength=ORDINARY)
        by_lane = np.bincount(lane.astype(int), weights=values, minlength=4)
        return np.r_[by_id.sum(), by_lane, sample@by_id]

    def metric(x):
        require(np.isfinite(x).all(), 'Missing evidence for a ratio')
        return dict(estimate=float(x[0]), lanes=x[1:5].tolist(), ci95=np.quantile(x[5:], [.025, .975]).tolist())

    n = pool(np.ones(len(d)))
    source_share = pool(source*short)/pool(source)

    def projected(weight):
        # Only the product changes. The source is always the absolute value
        # of the ordinary advantage at the next opening.
        transmitted = weight*source
        share = pool(transmitted*short)/pool(transmitted)
        return dict(mean=metric(pool(weight)/n), median=float(np.median(weight)),
                    geometric_mean=float(np.exp(np.log(weight).mean())),
                    short_weight_share=metric(pool(weight*short)/pool(weight)),
                    mean_abs_suffix=metric(pool(transmitted)/n),
                    short_suffix_share=metric(share), concentration_gain=metric(share-source_share))

    return dict(links=len(rows), short=int(short.sum()), main=int(m.sum()), nonmain=int(p.sum()),
                runner_other=int(own.sum()), corp_active=int(reactive.sum()),
                nonmain_fraction=metric(pool(p)/pool(d)), short_fraction=metric(pool(short)/n),
                short_source_share=metric(source_share), ordinary=projected(ACTOR**d),
                calibrated=projected(main_decay**m * VALUE**p))


def report(rows, *, draws=DRAWS):
    # One calibration, even for the four-main subset and every bootstrap draw.
    main = int(rows[:, 2].sum())
    nonmain = int(rows[:, 3:5].sum())
    main_decay = calibrate(main, nonmain)
    rng = np.random.default_rng(SEED)
    sample = rng.multinomial(ORDINARY, np.full(ORDINARY, 1/ORDINARY), draws)
    full = summarize(rows, main_decay, sample)
    four = summarize(rows[rows[:, 2] == 4], main_decay, sample)
    require(abs(full['ordinary']['geometric_mean']-full['calibrated']['geometric_mean']) < 1e-12,
            'Changed mean log attenuation')
    return dict(seed=SEED, draws=draws, short_max=SHORT, ordinary=ACTOR, main_decay=main_decay,
                nonmain_decay=VALUE, full=full, four=four)


def score():
    result = report(captures())
    # Reconcile with the independently reconstructed suffix in opening_credit.
    full = result['full']
    require(full['links'] == 25628
            and abs(full['ordinary']['mean']['estimate']-.087181) < 5e-7
            and abs(full['ordinary']['mean_abs_suffix']['estimate']-.003819) < 5e-7,
            'Does not reproduce E1279')
    return dict(captures=PINS, **result)


if __name__ == '__main__':
    print(json.dumps(score(), allow_nan=False, sort_keys=True))
