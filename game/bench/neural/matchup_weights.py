"""E1154. Fit Runner matchup weights using earlier audited Scratch self-play.

Run under CPU Python with the frozen E1134 dependencies. --replay checks
the direction on three later E1100 blocks (exploratory). --freeze builds
weights for a separate 40-round schedule before scoring any of its games.
No opponent panels, evaluation openings, private observations or current
outcomes enter a fit. Weights apply to games, not choices or game length.
"""
import argparse
import json
import os
from pathlib import Path
import sys

import numpy as np
from scipy import sparse
from scipy.sparse.linalg import lsmr
from scipy.special import expit

sys.path.insert(0, str(Path(__file__).resolve().parent))
import matchup_interaction as model
import matchup_replication as replication
from matchup_interaction import check, digest, ORDINARY

PROTOCOL = '0f1665181cd677c2efc1feb3eb1dbd5709dd208dce2c995bb3f8e12f4c06e760'
ROUNDS = 40
BLOCK = ROUNDS*ORDINARY
CAP = .5
VERSION = 'e1154-v1'


def lists(decks):
    # Deck labels, card order and the presentation of a choice are irrelevant.
    physical = [(d['side'], d['identity'], tuple(sorted(d['cards'].items()))) for d in decks]
    lookup = {k: i for i, k in enumerate(sorted(set(physical)))}
    return np.array([lookup[k] for k in physical])


def signals(history, future):
    """All old jobs contribute equally. A fold here is temporal, with no shared pair."""
    old, fit, y = history
    new, test = future
    check(fit.shape == (3*BLOCK, 2) and test.shape == (BLOCK, 2)
          and y.shape == (2, len(fit)) and np.isfinite(y).all() and np.isin(y, [0, .5, 1]).all(),
          'Changed time split or audited outcomes')
    pairs = np.vstack((fit, test+len(old)))
    decks = old+new
    ids = lists(decks)[pairs]
    check(len(np.unique(ids, axis=0)) == len(pairs), 'Reused physical pairing')
    counts, base, _, _, formats = model.features(decks, pairs)
    train, baseline = model.logistic(base[:len(fit)], y.mean(0), base[len(fit):])
    a, b = (model.components(counts, seat[:len(fit)], seat) for seat in pairs.T)
    within, cross = model.interactions(a, b, len(fit))
    self_only = model.correction(within, train, y.mean(0))
    edge = model.correction(cross, train, y.mean(0))
    risks = expit(np.array([baseline, baseline+self_only]))
    return ids[len(fit):], formats[len(fit):], risks, edge


def bounded(edge, groups, risks):
    """Bounded balancing without a post-hoc clip that breaks deck marginals.

    Saturate unusually large residuals at the scale of one RMS, then
    balance again. Uniform contraction preserves all linear constraints.
    """
    n = len(edge)
    check(n > 0 and edge.shape == (n,) and risks.shape == (2, n)
          and np.isfinite(edge).all() and np.isfinite(risks).all()
          and all(g.shape == (n,) for g in groups), 'Invalid predictions')
    x = sparse.hstack([*(model.indicators(g) for g in groups), sparse.csr_matrix(risks.T)], format='csr')
    scales = np.sqrt(x.power(2).sum(axis=0)).A1
    z = (x @ sparse.diags(1/np.maximum(scales, 1.e-12))).tocsr()

    def residual(a):
        b = lsmr(z, a, atol=1.e-13, btol=1.e-13, maxiter=2500)[0]
        return a-z @ b

    raw = residual(edge)
    check(np.std(raw) > 1.e-8, 'No pair-specific support')
    delta = residual(np.tanh(raw/np.std(raw)))
    delta *= CAP/max(1., np.max(np.abs(delta)))
    check(np.isfinite(delta).all() and delta @ edge > 0 and np.max(np.abs(delta)) <= CAP+1.e-12
          and np.max(np.abs(x.T @ delta)) < 1.e-7, 'Imbalanced or reversed weighting')
    return delta, x, raw


def intervention(ids, standard, risks, edge):
    check(ids.shape == (BLOCK, 2) and standard.shape == (BLOCK,) and standard.dtype == bool
          and np.array_equal(standard, np.tile(np.arange(ORDINARY) < 161, ROUNDS)),
          'Unexpected ordinary registration order')
    rounds = np.repeat(np.arange(ROUNDS), ORDINARY)
    delta, x, raw = bounded(edge, [*ids.T, 2*rounds+standard], risks)
    # Carry only the exact float32 multipliers the PPO learner can consume.
    table = np.ones((ROUNDS, 432), dtype='<f4')
    table[:, :ORDINARY] = (1+delta).reshape(ROUNDS, ORDINARY)
    weight = table[:, :ORDINARY].astype(float).ravel()
    shift = weight-1
    imbalance = float(np.max(np.abs(x.T @ shift)))
    check(imbalance < 2.e-5 and np.all((weight >= .5) & (weight <= 1.5))
          and np.all(table[:, ORDINARY:] == 1.), 'Unusable float32 weights')
    return table, dict(sha256=digest(table.tobytes()), max_imbalance=imbalance,
                       changed=int(np.count_nonzero(shift)), mean_moved=float(np.abs(shift).mean()/2),
                       effective_fraction=float(weight.mean()**2/np.mean(weight**2)),
                       linear_moved=float(np.abs(raw).mean()/np.max(np.abs(raw))*CAP/2),
                       **{name: float(np.abs(shift[mask]).mean()/2)
                          for name, mask in [('standard', standard), ('open', ~standard)]})

def estimate(table, labels):
    """How much extra historical Runner loss would receive weight? No policy change."""
    check(table.shape == (ROUNDS, 432) and np.isfinite(table).all() and np.all(table[:, ORDINARY:] == 1)
          and np.all((table >= .5) & (table <= 1.5)) and labels.shape == (2, BLOCK)
          and np.isin(labels, [0, .5, 1]).all(), 'Invalid comparison')
    shift = table[:, :ORDINARY].astype(float)-1
    check(np.max(np.abs(shift.sum(1))) < 2.e-5 and np.abs(shift).mean() > 0,
          'Unbalanced round totals')
    # Bootstrap paired rounds, retaining both devices and all registrations.
    contribution = shift * (labels.reshape(2, ROUNDS, ORDINARY)-.5)
    per_round = 100*contribution.mean((0, 2))
    draws = np.random.default_rng(1154).integers(ROUNDS, size=(5000, ROUNDS))
    ci = np.quantile(per_round[draws].mean(1), [.025, .975])
    devices = 100*contribution.mean((1, 2))
    formats = {k: float(100*contribution[:, :, s].mean())
               for k, s in [('standard', slice(0, 161)), ('open', slice(161, None))]}
    moved = np.abs(shift).mean()/2
    return dict(loss_pp=float(per_round.mean()), paired95_pp=ci.tolist(),
                per_device_pp=devices.tolist(), per_format_pp=formats,
                balanced_gap_pp=float(per_round.mean()/moved),
                passes=bool(ci[0] > 0 and min(devices) > 0 and min(formats.values()) > 0))


def target(raw, start=0):
    doc = json.loads(raw)
    decks = doc['decks']
    rows = doc['registrations'][start:start+ROUNDS]
    check(len(rows) == ROUNDS and all(len(row) == 432 for row in rows), 'Incomplete target')
    for row in rows:
        for i, (corp, runner) in enumerate(row):
            fmt = ('standard' if i < 161 else 'open') if i < ORDINARY else ('starter' if i == 430 else 'boosted')
            check(type(corp) is type(runner) is int and 0 <= corp < len(decks) and 0 <= runner < len(decks)
                  and decks[corp]['side'] == 'corp' and decks[runner]['side'] == 'runner'
                  and decks[corp]['format'] == decks[runner]['format'] == fmt, 'Invalid registered pair')
    return decks, np.array(rows)[:, :ORDINARY].reshape(-1, 2)


def check_source():
    check(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
          and replication.protocol()['protocol_sha256'] == PROTOCOL
          and ORDINARY == 430 and model.MID == replication.START == 3*ROUNDS,
          'Expected frozen E1134 operator and CPU')


def replay():
    """Exploratory check using the same jobs as E1133/E1134 in chronological order."""
    check_source()
    old, fit, outcomes, _ = model.load()
    new, later, labels, archives = replication.load()
    reports = []
    for i in range(3):
        take = slice(i*BLOCK, (i+1)*BLOCK)
        table, report = intervention(*signals((old, fit, outcomes), (new, later[take])))
        reports.append(dict(start=120+i*ROUNDS, design=report, contrast=estimate(table, labels[:, take])))
    return dict(version=VERSION, archives=archives, reports=reports)


def prepare():
    """Freeze the first subsequent 40 rounds before reading any of their results."""
    import age_registration
    check_source()
    raw = age_registration.table()
    check(age_registration.START == 2472 and len(json.loads(raw)['registrations']) == ROUNDS,
          'Unexpected schedule')
    old, fit, outcomes, archives = replication.load()
    table, report = intervention(*signals((old, fit, outcomes), target(raw)))
    spec = dict(version=VERSION, protocol=PROTOCOL, source=replication.source_hash(sys.modules[__name__]),
                archives=archives, target=digest(raw), start=2472, rounds=ROUNDS, design=report,
                primary='ordinary PPO in E1115, conditional paired 95% lower bound above zero, '
                        'positive in both jobs and formats', secondary='decision clock descriptive only')
    return table, spec


def freeze(folder):
    table, spec = prepare()
    raw = json.dumps(spec, allow_nan=False, sort_keys=True, separators=(',', ':')).encode()
    folder.mkdir()
    for name, data in [('game.f32', table.tobytes()), ('design.json', raw)]:
        with (folder/name).open('xb') as out:
            out.write(data)
        check((folder/name).read_bytes() == data, 'Failed design readback')
    return dict(design_sha256=digest(raw), **spec)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument('--replay', action='store_true')
    group.add_argument('--freeze', type=Path, metavar='NEW_DIR')
    args = parser.parse_args()
    print(json.dumps(replay() if args.replay else freeze(args.freeze), allow_nan=False))
