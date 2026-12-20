"""E630. Does the E628 cross-lane gradient gap survive matched menu budgets?

Use E610 parent activations and the original fixed actions. Rejoin the typed
phase in memory from audited replay. Score .8 GAE at the two frozen parents.
No weights, labels from evaluations, new draws or gradient updates are needed.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from action_control import games
from dual_report import require
import opening_tapes
from step_fit import FOLDS, PARENTS, WIDTH, data


PHASES = ('action', 'response', 'other')
SEATS = ('corp', 'runner')
METRICS = ('raw', 'menu', 'damped')


def phase_index(arm, lane, rows):
    """Check the order of every game, seat, width and pick before using phase."""
    from paired_capacity import run
    path, ordinary = opening_tapes.load(arm, lane)
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    expected = np.array(list(map(len, choices)))
    cursor = np.zeros(len(choices), dtype=int)
    index = np.empty(len(rows), dtype=int)
    start = 0
    require(ordinary == tuple(range(430)), 'Unexpected ordinary games')

    def join(batch):
        nonlocal start
        g = np.array([r['i'] for r in batch])
        head = np.array([np.frombuffer(r['row'], '<i2', count=8) for r in batch])
        require(len(np.unique(g)) == len(g) and (head[:, 2:4] == [-1, 0]).all(), 'Bad replay batch')
        pick = np.array([choices[i][cursor[i]] for i in g])
        cursor[g] += 1
        take = (g < len(ordinary)) & (head[:, 1] > 1)
        end = start+int(take.sum())
        keys = np.column_stack((g, head[:, 4], head[:, 1], pick))
        require(np.array_equal(rows[start:end, :4], keys[take]), 'Changed menu order or selection')
        phase = head[take, 7]
        index[start:end] = np.where(phase == 2, 0, np.where(phase == 6, 1, 2))
        start = end

    proof = run(arm, lane, join)
    require(start == len(rows) and np.array_equal(cursor, expected), 'Missing phase joins')
    return index, proof


def components(tape, phase):
    rows, ids = tape[2], tape[4]
    counts = np.zeros((len(ids), 2, 3), dtype=int)
    grad = np.zeros((*counts.shape, WIDTH))
    fisher = np.zeros((FOLDS, 2, WIDTH, WIDTH))
    for s in range(2):
        take = rows[:, 1] == s
        group = phase[take][rows[take, 0].argsort(kind='stable')]
        start = 0
        # Compute credit before the phase split, including windows of every kind.
        for i, target, choice, x, p in games(tape, s):
            labels = group[start:start+len(target)]
            start += len(target)
            counts[i, s] = np.bincount(labels, minlength=3)
            np.add.at(grad[i, s], labels, choice*target[:, None])
            fisher[ids[i] % FOLDS, s] += x.T @ (x*p[:, None])
        require(start == len(group), 'Missing choices')
    return grad, counts, fisher


def metric_matrices(fisher):
    """Measure raw gradients, induced logit shifts and damped natural steps."""
    eig, basis = np.linalg.eigh(fisher)
    scale = eig.mean()
    require(scale > 0 and eig.min() >= -1e-9*scale, 'Invalid held-out geometry')
    normalized = np.maximum(eig/scale, 0)
    return (np.eye(len(eig)), basis*np.sqrt(normalized), basis/np.sqrt(1+normalized))


def cosine(x, y):
    norm = np.linalg.norm(x, axis=-1)*np.linalg.norm(y, axis=-1)
    require((norm > 0).all(), 'No gradient')
    return np.sum(x*y, axis=-1)/norm


def disagreement(parts):
    """Attribute 1-cos by phase, sharing cross-terms equally between phases."""
    total = parts.sum(1)
    normalized = parts/np.linalg.norm(total, axis=1)[:, None, None]
    diff = normalized[0]-normalized[1]
    contributions = .5*diff @ diff.sum(0)
    require(np.isclose(contributions.sum(), 1-cosine(*total)), 'Bad phase decomposition')
    return dict(zip(PHASES, contributions.tolist(), strict=True))


def subsets(ids, counts, k, draws=256):
    """Only non-test counts determine the budget. Keep each deal alias together."""
    outside = ids % FOLDS != k
    groups = np.unique(ids[~outside])
    corp, runner = counts[:, outside].sum(axis=(0, 1, 3))
    limit = round(len(groups)*float(corp)/float(runner))
    require(0 < limit < len(groups), 'Need a shorter comparable menu budget')
    rng = np.random.default_rng(630+k)
    include = np.zeros((draws, int(ids.max())+1), dtype=bool)
    for dest in include:
        dest[rng.choice(groups, size=limit, replace=False)] = True
    return include[:, ids]


def fold(ids, grad, counts, fisher, k):
    full = (ids % FOLDS == k)[None, :]
    small = subsets(ids, counts, k)
    result = {}
    for s, seat in enumerate(SEATS):
        metric = metric_matrices(fisher[np.arange(FOLDS) != k, s].sum(0))
        result[seat] = {}
        for name, mask in [('full', full), ('small', small)]:
            # Each mask selects complete games on the same registrations in
            # each independent stream. Never truncate the longer seat.
            parts = np.stack([mask @ lane[:, s].sum(1) for lane in grad])
            budgets = np.stack([mask @ lane[:, s].sum(1) for lane in counts])
            similarity = {key: float(cosine(*(parts @ m)).mean())
                          for key, m in zip(METRICS, metric, strict=True)}
            result[seat][name] = dict(games=float(mask.sum(1).mean()),
                                      choices=float(budgets.mean()), **similarity)
        parts = grad[:, full[0], s].sum(1)
        result[seat]['gap'] = disagreement(parts)
        result[seat]['phase_cos'] = dict(zip(PHASES, cosine(*parts).tolist(), strict=True))
        result[seat]['omit_cos'] = dict(zip(PHASES, cosine(*(parts.sum(1, keepdims=True)-parts)).tolist(),
                                            strict=True))
    return result


def average(rows):
    if isinstance(rows[0], dict):
        return {key: average([r[key] for r in rows]) for key in rows[0]}
    return float(np.mean(rows))


def run(folder, arm, reference):
    with np.load(reference/f'gae-{arm}.npz', allow_pickle=False) as f:
        notes = json.loads(f['report'].item())
    parts, proofs, ids = [], [], None
    for lane in (0, 1):
        tape = data(folder/f'{arm}{lane}.npz', arm, lane)
        require(tape[-1] == notes['capture_sha256'][lane] and notes['arm'] == arm
                and notes['parent'] == PARENTS['span-'+arm]['checkpoint']
                and (ids is None or np.array_equal(ids, tape[4])), 'Wrong activations or pairing')
        ids = tape[4]
        phase, proof = phase_index(arm, lane, tape[2])
        parts.append(components(tape, phase))
        proofs.append(proof)
        print(arm, lane, len(phase), flush=True)
        del tape
    grad, counts, fisher = map(np.stack, zip(*parts, strict=True))
    folds = [fold(ids, grad, counts, fisher.sum(0), k) for k in range(FOLDS)]
    return dict(parent=notes['parent'], captures=notes['capture_sha256'], proof=proofs,
                counts={s: dict(zip(PHASES, counts[:, :, i].sum((0, 1)).tolist(), strict=True))
                        for i, s in enumerate(SEATS)}, mean=average(folds), folds=folds)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folder', type=Path)
    p.add_argument('out', type=Path)
    p.add_argument('--reference', type=Path, default=Path('.neural/step-e610'))
    args = p.parse_args()
    reports = {a: run(args.folder, a, args.reference) for a in 'ab'}
    raw = json.dumps(reports, allow_nan=False, indent=2).encode()
    with args.out.open('xb') as f:
        f.write(raw)
    print(sha256(raw).hexdigest())
    print(json.dumps([r['mean'] for r in reports.values()], indent=2))
