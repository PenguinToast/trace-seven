"""E1133. Can we rank difficult pairings independently of deck strength?

From the operator game directory run python -IB <research>/matchup_interaction.py.
Reads only published E1100 training receipts, no model weights, evaluation or
policy training. Output is an aggregate report on stdout.
"""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile

import numpy as np
from scipy import sparse
from scipy.optimize import minimize
from scipy.sparse.linalg import lsmr
from scipy.special import expit

sys.path.insert(0, str(Path(__file__).resolve().parent))
import published_window
import sweep_results as sweep

# The first 240 alternating markers as published at generation 13. A newer
# publication is admissible only if it authenticates this same prefix.
ATTEMPT = 'attempt-c804e8dbce1f407291d42e6d15e97081'
PINS = {
    'sweep-a': '307d8669325fc15d731be42cd64b69bea8c2a0314927740a1b16965d7dfb2be9',
    'sweep-b': '87094fa90d5732d5cb11760ccdb704a94a6c291458a087f643b8831f2a401278',
}
MID, ORDINARY, FOLDS = 120, 430, 3
DIMS, RIDGE, SHRINK = 16, 32., 8000.
REPS = 5000


def check(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return sha256(data).hexdigest()


def verify_prefix(window, name):
    check(window['count'] >= 2*MID, 'Insufficient E1100 history')
    markers = window['markers']
    value = ''.join(markers[f'lane{s}/{i:04d}'] for i in range(MID) for s in (0, 1))
    check(digest(value.encode()) == PINS[name], 'Changed E1100 midpoint')


def load():
    root = sweep.plan.TARGET
    attempt = root/ATTEMPT
    jobs, course, scripts = sweep._inputs(attempt)
    check([j['name'] for j in jobs] == list(PINS) and sweep.MID == MID, 'Wrong E1100 inputs')
    with tarfile.open(root/'inputs.tar.gz', 'r|gz') as tar:
        member = next(item for item in tar if item.name == str(sweep.plan.TABLE).replace('\\', '/'))
        data = tar.extractfile(member).read()
    check(digest(data) == sweep.plan.registration.TABLE, 'Changed E1100 decks')
    doc = json.loads(data)
    decks = doc['decks']
    rows = doc['registrations'][:MID]
    check(len(rows) == MID and all(len(row) == 432 for row in rows), 'Incomplete registrations')
    pairs = np.array([row[:ORDINARY] for row in rows]).reshape(-1, 2)
    check(all(decks[c]['side'] == 'corp' and decks[r]['side'] == 'runner'
              and decks[c]['format'] == decks[r]['format'] in ('standard', 'open')
              for c, r in pairs), 'Changed seat or format')
    archives = {}
    outcomes = np.empty((2, 2, MID, ORDINARY))
    for j, job in enumerate(jobs):
        name = job['name']
        files, window, sha = published_window.read(attempt, job)
        verify_prefix(window, name)
        summary = sweep._review(files, window, job, course, scripts)
        archives[name] = dict(publication=sha, markers=window['count'], prefix=PINS[name],
                              rates=[summary['training'][k]['rate'] for k in ('lane0', 'lane1')])
        for slot in (0, 1):
            for i, row in enumerate(rows):
                key = f'lane{slot}/{i:04d}'
                proof = files[key+'.ready.json']
                marker = json.loads(proof)
                check(digest(proof) == window['markers'][key] and
                      all(digest(files[key+s]) == marker['files'][s] for s in ('.json', '.audit.json')),
                      'Unbound training files')
                spec = json.loads(files[key+'.json'])
                audit = json.loads(files[key+'.audit.json'])
                check(spec['seed'] == f'{name}-{slot}/{i}/0' and spec['mode'] == 'policy'
                      and spec['games'] == 432 and spec['pairs'] == [[decks[c], decks[r]] for c, r in row]
                      and audit['streamed'] is True and len(audit['checked']) == 432 and
                      all(d['deal'] == k and d['winner'] in ('corp', 'runner')
                          for k, d in enumerate(audit['checked'])), 'Changed training schedule or audit')
                outcomes[j, slot, i] = [d['winner'] == 'corp' for d in audit['checked'][:ORDINARY]]
        del files
    return decks, pairs, outcomes.mean(axis=1).reshape(2, -1), archives


def assignment(identities, n=FOLDS):
    """Balance exposure using the schedule alone. Never partition by outcomes."""
    weights = Counter(identities)
    totals = [0]*n
    groups = [[] for _ in totals]
    result = {}
    for key in sorted(weights, key=lambda k: (-weights[k], k)):
        j = min(range(n), key=lambda q: totals[q])
        totals[j] += weights[key]
        groups[j].append(key)
        result[key] = j
    check(min(totals) > 0, 'Not enough identities')
    return np.array([result[k] for k in identities]), groups


def splits(ids, boundary):
    # Per fold both identities of each held row are entirely absent from fit.
    for i in range(FOLDS):
        for j in range(FOLDS):
            groups = np.array([i, j])
            train = np.flatnonzero((ids[:boundary] != groups).all(axis=1))
            test = np.flatnonzero((ids[boundary:] == groups).all(axis=1))+boundary
            check(len(train) and len(test), 'Empty identity fold')
            yield i, j, train, test


def features(decks, pairs):
    cards = sorted({k for d in decks for k in d['cards']})
    lookup = {k: i for i, k in enumerate(cards)}
    counts = np.zeros((len(decks), len(cards)), dtype=np.float32)
    for row, deck in zip(counts, decks):
        for k, n in deck['cards'].items():
            row[lookup[k]] = n/3
    hashed = sparse.csr_matrix(counts, dtype=float)
    corp, runner = pairs.T
    labels, groups, additive = [], {}, []
    for side, seat in [('corp', corp), ('runner', runner)]:
        identities = [decks[i]['identity'] for i in seat]
        fold, groups[side] = assignment(identities)
        labels.append(fold)
        additive.append(indicators(identities))
        additive.append(hashed[seat])
    standard = np.array([decks[i]['format'] == 'standard' for i in corp])
    additive.append(sparse.csr_matrix(standard[:, None], dtype=float))
    base = sparse.hstack(additive, format='csr')
    return counts, base, np.stack(labels, axis=1), groups, standard


def indicators(keys):
    _, idx = np.unique(keys, return_inverse=True)
    return sparse.csr_matrix((np.ones(len(idx)), (np.arange(len(idx)), idx)))


def logistic(x, y, test):
    """Sum of Bernoulli losses with L2 penalty on all except the intercept."""
    def objective(w):
        a = x @ w[1:] + w[0]
        error = expit(a)-y
        nll = (np.logaddexp(0., a)-y*a).sum() + .5*RIDGE*(w[1:] @ w[1:])
        return nll, np.r_[error.sum(), x.T @ error+RIDGE*w[1:]]

    result = minimize(objective, np.zeros(x.shape[1]+1), jac=True, method='L-BFGS-B',
                      options={'ftol': 1.e-11, 'maxiter': 250})
    check(result.success, 'Failed additive fit')
    w = result.x
    return x @ w[1:]+w[0], test @ w[1:]+w[0]


def components(counts, references, target):
    """Each seat has a separate, in-fold PCA with frequency weights per registration."""
    ids, freq = np.unique(references, return_counts=True)
    use = np.any(counts[ids] != 0, axis=0)
    x = counts[ids][:, use].astype(float)
    mean = np.average(x, axis=0, weights=freq)
    x -= mean
    variance, vectors = np.linalg.eigh(x.T @ (freq[:, None]*x)/freq.sum())
    check(variance[-DIMS] > 1.e-10, 'Insufficient within-seat variation')
    transform = vectors[:, -DIMS:]/np.sqrt(variance[-DIMS:])
    ids, inverse = np.unique(target, return_inverse=True)
    return np.clip((counts[ids][:, use]-mean) @ transform, -4., 4.)[inverse]


def interactions(a, b, train_size):
    # 256 features each. The within arm has all 120 distinct products plus
    # the 8 highest variance component squares for each seat.
    i, j = np.triu_indices(DIMS, 1)
    within = np.column_stack([p for x in (a, b) for p in (x[:, i]*x[:, j], x[:, -8:]**2)])
    cross = (a[:, :, None]*b[:, None, :]).reshape(len(a), -1)
    for x in (within, cross):
        train = x[:train_size]
        x -= train.mean(axis=0)
        x /= np.maximum(train.std(axis=0), 1.e-6)
    return within, cross


def correction(x, logits, y):
    """One ridge-regularized Newton step at a common frozen additive baseline."""
    train = x[:len(y)]
    p = expit(logits)
    gram = train.T @ ((p*(1-p))[:, None]*train)
    coeff = np.linalg.solve(gram+SHRINK*np.eye(len(gram)), train.T @ (y-p))
    return x[len(y):] @ coeff


def predict(decks, pairs, outcomes, boundary):
    counts, base, ids, groups, standard = features(decks, pairs)
    check(outcomes.shape == (2, len(pairs)), 'Wrong training labels')
    scores = np.full((2, 3, len(pairs)-boundary), np.nan)
    folds = []
    for i, j, fit, held in splits(ids, boundary):
        rows = pairs[np.r_[fit, held]]
        features_ab = interactions(*(components(counts, seat[:len(fit)], seat)
                                     for seat in rows.T), len(fit))
        train, test = base[fit], base[held]
        for k in range(2):
            y = outcomes[k, fit]
            logits, baseline = logistic(train, y, test)
            scores[k, 0, held-boundary] = baseline
            for col, x in enumerate(features_ab, start=1):
                scores[k, col, held-boundary] = baseline+correction(x, logits, y)
        folds.append(dict(corp=i, runner=j, earlier=len(fit), later=len(held)))
    check(np.isfinite(scores).all(), 'Incomplete held predictions')
    return scores, standard[boundary:], groups, folds


def balance(edge, groups, risks):
    """Orthogonal projection using observed edges and predictions only.

    Positive and negative weights each sum to one. Every physical Corp list,
    Runner list, and round by format has identical total weight in the
    two subsets. Also remove variation explained by both control risks.
    """
    margins = sparse.hstack([indicators(g) for g in groups], format='csr')
    x = sparse.hstack([margins, sparse.csr_matrix(risks.T)], format='csr')
    norms = np.sqrt(x.power(2).sum(axis=0)).A1
    design = (x @ sparse.diags(1/np.maximum(norms, 1.e-12))).tocsr()
    beta = lsmr(design, edge, atol=1.e-12, btol=1.e-12, maxiter=2500)[0]
    w = edge-design @ beta
    mass = w[w > 0].sum()
    check(mass > 1.e-7, 'No independent pairing support')
    w /= mass
    error = float(np.max(np.abs(x.T @ w)))
    check(error < 1.e-8, 'Unbalanced pair contrast')
    ess = [float(1/(a @ a)) for a in (np.maximum(w, 0.), np.minimum(w, 0.))]
    return w, dict(ess=ess, max_imbalance=error, supported=int((abs(w) > 1.e-11).sum()))


def contrast(scores, labels, pairs, rounds, standard):
    """y=1 for Corp win, i.e. a Runner loss. No outcomes enter balancing."""
    p = expit(scores)
    w, quality = balance(scores[2]-scores[0], [*pairs.T, rounds*2+standard], p[:2])
    loss = np.logaddexp(0., scores)-scores*labels
    n = rounds.max()+1
    by_round = np.stack([np.bincount(rounds, weights=x) for x in
                         ((loss[0]-loss[2])/len(labels), (loss[1]-loss[2])/len(labels),
                          w*(labels-.5))], axis=1)*n
    formats = {}
    for name, mask in [('standard', standard), ('open', ~standard)]:
        local = w[mask]
        mass = local[local > 0].sum()
        check(mass > 1.e-8, 'Missing format support')
        formats[name] = dict(pairs=int(mask.sum()), mean_nll=loss[:, mask].mean(axis=1).tolist(),
                             contrast=float(local @ labels[mask]/mass), mass=float(mass))
    return by_round, dict(mean_nll=loss.mean(axis=1).tolist(), by_format=formats, **quality)


def judge(rounds, diagnostics):
    """Paired bootstrap of held rounds, conditional on fitted scores and weights."""
    draw = np.random.default_rng(1133).integers(len(rounds[0]), size=(REPS, len(rounds[0])))
    estimates = rounds.mean(axis=1)
    pooled = rounds.mean(axis=0)
    interval = np.quantile(pooled[draw].mean(axis=1), [.025, .975], axis=0)
    passed = ((interval[0] > 0).all() and (estimates > 0).all()
              and all(min(d['ess']) >= 500 for d in diagnostics))
    return dict(metrics=['additive_minus_cross_nats', 'within_minus_cross_nats', 'runner_loss_gap'],
                by_direction=estimates.tolist(), mean=pooled.mean(axis=0).tolist(),
                lower=interval[0].tolist(), upper=interval[1].tolist(), pass_screen=bool(passed))


def report():
    decks, pairs, labels, archives = load()
    boundary = MID//2*ORDINARY
    scores, standard, groups, folds = predict(decks, pairs, labels, boundary)
    rounds = np.repeat(np.arange(MID//2), ORDINARY)
    contrasts, diagnostics = [], []
    for i, direction in enumerate(('A_to_B', 'B_to_A')):
        row, info = contrast(scores[i], labels[1-i, boundary:], pairs[boundary:], rounds, standard)
        diagnostics.append(dict(direction=direction, **info))
        contrasts.append(row)
    return dict(archives=archives, fit_rounds=[0, MID//2-1], score_rounds=[MID//2, MID-1],
                games=int(labels.size*2), groups=groups, folds=folds, nll_order=['additive', 'within', 'cross'],
                bootstrap=REPS, diagnostics=diagnostics, **judge(np.array(contrasts), diagnostics))


if __name__ == '__main__':
    print(json.dumps(report(), sort_keys=True, allow_nan=False, indent=2))
