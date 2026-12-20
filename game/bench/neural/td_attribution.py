"""E632. Where does credit for a main action arise in the seat's .8 trace?

Run td_attribution.py DIR ARM from game/ after step_capture.py for both
lanes. Only offline analysis sees subsequent decisions. Save sufficient
per-game gradients to examine other combinations without another capture.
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
from seat_reproducibility import SEATS, average, cosine, phase_index
from step_fit import FOLDS, PARENTS, WIDTH, data


LAGS = ('immediate', 'one_to_three', 'four_plus')
JUMPS = ('no_reply', 'one_reply', 'multiple_replies', 'terminal')
DECAY = .8


def split_trace(values, result, positions):
    """Attribute a TD change to its own transition and lag from the origin.

    positions indexes one seat in the joint voluntary chronology of one
    game. A gap counts opposing voluntary choices only *during that jump*.
    Any trailing opposing choices belong to the separate terminal bucket.
    """
    positions = np.asarray(positions)
    values = np.asarray(values, dtype=float)
    require(values.shape == positions.shape and positions.ndim == 1 and positions.size > 0
            and positions.dtype.kind in 'iu' and positions[0] >= 0
            and (positions[1:] > positions[:-1]).all(), 'Bad voluntary chronology')
    bucket = np.full(len(positions), 3, dtype=int)
    bucket[:-1] = np.minimum(np.diff(positions)-1, 2)
    delta = np.diff(values, append=result)
    # Run the same recursion on ones to measure discounted exposure.
    first = np.eye(len(JUMPS))[bucket, :, None] * np.column_stack((delta, np.ones(len(delta))))[:, None, :]
    trace = np.zeros((len(first)+4, len(JUMPS), 2))
    for i in range(len(first)-1, -1, -1):
        trace[i] = first[i] + DECAY*trace[i+1]
    far = DECAY**4 * trace[4:]
    near = trace[:-4] - first - far
    parts = np.stack((first, near, far), axis=1)
    return parts[..., 0], parts[..., 1]


def decompose(tape, phase):
    """Keep the origin's phase fixed even when later values cross phases."""
    rows, values, ids = tape[2:5]
    order = rows[:, 0].argsort(kind='stable')
    groups = np.split(order, np.cumsum(np.bincount(rows[:, 0], minlength=len(ids)))[:-1])
    shape = (len(ids), len(SEATS), len(LAGS), len(JUMPS))
    grad = np.zeros((*shape, WIDTH))
    mass = np.zeros(shape)
    rest = np.zeros((*shape[:2], WIDTH))
    seen = 0
    for s in range(len(SEATS)):
        for game, target, x, _, _ in games(tape, s):
            idx = groups[game]
            positions = np.flatnonzero(rows[idx, 1] == s)
            take = idx[positions]
            seen += len(take)
            contributions, exposure = split_trace(values[take], rows[take[-1], 4], positions)
            main = phase[take] == 0
            require(np.allclose(contributions.sum((1, 2)), target, rtol=0, atol=1e-12)
                    and np.allclose(exposure.sum((1, 2)), np.cumsum(DECAY**np.arange(len(take)))[::-1]),
                    'Trace or discounted mass does not recompose')
            mass[game, s] = exposure[main].sum(0)
            grad[game, s] = np.einsum('ijk,il->jkl', contributions[main], x[main])
            rest[game, s] = target[~main] @ x[~main]
            require(np.allclose(grad[game, s].sum((0, 1)) + rest[game, s], target @ x, rtol=0, atol=1e-10),
                    'Missing game gradient')
    require(seen == len(phase) == len(rows) and round(mass[:, :, 0].sum()) == int((phase == 0).sum()),
            'Missing choices')
    return grad, mass, rest


def attribute(parts):
    """Split cross-stream cosine and 1 minus cosine, sharing cross terms."""
    left, right = parts
    x, y = left.sum(0), right.sum(0)
    value = float(cosine(x, y))
    a, b = left/np.linalg.norm(x), right/np.linalg.norm(y)
    agreement = .5*(a @ b.sum(0) + b @ a.sum(0))
    gap = .5*(a-b) @ (a-b).sum(0)
    require(np.isclose(agreement.sum(), value) and np.isclose(gap.sum(), 1-value),
            'Attribution does not sum to observed similarity and disagreement')
    return value, agreement, gap


def fold(main, rest):
    # Retain the E630 full-history reference for a recomposition check.
    full, _, gaps = attribute(np.stack([main.sum((1, 2)), rest], axis=1))
    similarity, agreement, gap = attribute(main.reshape(2, -1, WIDTH))
    result = dict(full=full, main=similarity, main_gap_in_full=float(gaps[0]))
    for k, lag in enumerate(LAGS):
        result[lag] = {}
        for j, jump in enumerate(JUMPS):
            b = k*len(JUMPS)+j
            result[lag][jump] = dict(agreement=float(agreement[b]), gap=float(gap[b]))
    return result


def marginals(mean, exposure):
    """Use the same denominators for each signed contribution to the gap."""
    gap = 1 - mean['main']
    result = {}
    for name in (*LAGS, *JUMPS):
        terms = [(i, j, mean[lag][jump]) for i, lag in enumerate(LAGS)
                 for j, jump in enumerate(JUMPS) if name in (lag, jump)]
        mass = sum(exposure[i, j] for i, j, _ in terms)
        agreement = sum(row['agreement'] for _, _, row in terms)
        difference = sum(row['gap'] for _, _, row in terms)
        result[name] = dict(exposure_share=float(mass/exposure.sum()), agreement=agreement,
                            gap_share=difference/gap if gap > 1e-12 else None)
    return result


def summarize(ids, grad, mass, rest):
    results = {}
    for s, seat in enumerate(SEATS):
        folds = []
        for k in range(FOLDS):
            take = ids % FOLDS == k
            folds.append(fold(grad[:, take, s].sum(1), rest[:, take, s].sum(1)))
        exposure = mass[:, :, s].sum((0, 1))
        mean = average(folds)
        results[seat] = dict(folds=folds, mean=mean, actions=int(round(exposure[0].sum())),
                             exposure=exposure.tolist(), marginals=marginals(mean, exposure))
    return results


def run(folder, arm, reference):
    with np.load(reference/f'gae-{arm}.npz', allow_pickle=False) as f:
        notes = json.loads(f['report'].item())
    parts, proofs, ids = [], [], None
    for lane in (0, 1):
        tape = data(folder/f'{arm}{lane}.npz', arm, lane)
        require(notes['parent'] == PARENTS['span-'+arm]['checkpoint'] and notes['arm'] == arm
                and notes['method'] == 'gae' and notes['capture_sha256'][lane] == tape[-1]
                and (ids is None or np.array_equal(ids, tape[4])), 'Changed captures or registration order')
        ids = tape[4]
        phase, proof = phase_index(arm, lane, tape[2])
        proofs.append(dict(**proof, voluntary=len(phase)))
        parts.append(decompose(tape, phase))
        del tape
        print(arm, lane, len(phase), flush=True)
    grad, mass, rest = map(np.stack, zip(*parts, strict=True))
    seats = summarize(ids, grad, mass, rest)
    # Arrays indexed by lane, game, seat, lag, transition and weight.
    path = folder/f'td-{arm}.npz'
    with path.open('xb') as out:
        np.savez(out, ids=ids, grad=grad, mass=mass, rest=rest, lags=LAGS, jumps=JUMPS, seats=SEATS,
                 captures=notes['capture_sha256'], parent=notes['parent'])
    return dict(parent=notes['parent'], captures=notes['capture_sha256'], proof=proofs,
                archive=sha256(path.read_bytes()).hexdigest(), lags=LAGS, jumps=JUMPS, seats=seats)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('arm', choices=['a', 'b'])
    parser.add_argument('--reference', type=Path, default=Path('.neural/step-e610'))
    args = parser.parse_args()
    report = run(args.folder, args.arm, args.reference)
    raw = json.dumps(report, allow_nan=False, indent=2).encode()
    with (args.folder/f'td-{args.arm}.json').open('xb') as out:
        out.write(raw)
    print(sha256(raw).hexdigest(), report['archive'])
