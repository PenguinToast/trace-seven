"""E1094. Exact shared-draw discrepancy for the two E1087 captures.

On the GPU worker beside the pinned actor_graph.py and E1027 model.py run
python -IB actor_drift.py IN.npz CHECKPOINT [--frame 200]. No simulator.
These are conditional differences at fixed observations and memory.
Self-play uses T=1, no added exploration mixture (entropy is a learner
loss). T=.6 is a separate evaluation-temperature sensitivity only.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_graph as graph
from dual_report import require


FRAMES = '6fc9fc5b725f909ec8a32a0c08544f4dbfa041b44dfc3324aff3e490fdfe36ea'
BENCH = 'b7c3410f605bbf2bc1c4ef932ba116e9b0c073d54a58316383b8f19a025e088a'
MODEL = '60f628a2c4d560bf8e889cc70c0f9ad451c465c2034b1394d9418f2f002457fb'
# E1027 arena.py f074ad15e6cab1585301b8f424f8412d2fe3bc076454efc6d681746f1c3792ed
# pin the concatenated _draws and _sample sources, including final newlines.
SAMPLER = '0484b15412a68edf884a4a690ca400548ec06f9ab2dac1218b90f7b87245332a'
DRAWS = 1 << 24


def cuts(logp):
    """First integer draw passing each float32 CDF edge, or DRAWS.

    The sampler counts edges <= threshold. Rounded multiplication and
    the nextafter cap matter, so ceil(edge/total * DRAWS) is insufficient.
    """
    require(logp.dtype == np.float32 and logp.ndim == 2 and logp.size, 'Expected FP32 menu')
    cdf = np.exp(logp).cumsum(axis=1)
    total = cdf[:, -1:]
    require(np.isfinite(total).all() and (total > 0).all(), 'Invalid distribution')
    cap = np.nextafter(total, np.float32(0))
    low = np.full(cdf.shape, -1, dtype=np.int32)
    high = np.full_like(low, DRAWS)
    for _ in range(25):
        mid = (low+high)//2
        # -1 and DRAWS are sentinels, never sampled. Leave closed
        # intervals alone, including leading zeros and trailing padding.
        draws = mid.astype(np.float32)*np.float32(2.**-24)
        passed = np.minimum(total*draws, cap) >= cdf
        active = high-low > 1
        high = np.where(active & passed, mid, high)
        low = np.where(active & ~passed, mid, low)
    require((high-low == 1).all() and (high[:, -1] == DRAWS).all(), 'Incomplete draw grid')
    return np.pad(high, ((0, 0), (1, 0)))


def distributions(first, second):
    """Compare exact sampler marginals and intersection of equal-action intervals."""
    require(first.shape == second.shape, 'Different menu shape')
    a, b = cuts(first), cuts(second)
    left = np.maximum(a[:, :-1], b[:, :-1])
    right = np.minimum(a[:, 1:], b[:, 1:])
    differences = DRAWS-np.maximum(0, right-left).sum(axis=1)
    changes = np.diff(b)-np.diff(a)
    tv = np.maximum(changes, 0).sum(axis=1)
    require((tv <= differences).all(), 'Impossible coupling')
    rows = {}
    for i in np.flatnonzero(differences):
        # The first unequal edge is a witness even if several intervals
        # have zero mass or one draw crosses more than one boundary.
        edge = np.flatnonzero(a[i] != b[i])[0]
        witness = int(min(a[i, edge], b[i, edge]))
        picks = [int(np.searchsorted(x[i, 1:], witness, side='right')) for x in (a, b)]
        require(picks[0] != picks[1], 'Missing shared-draw witness')
        j = int(np.abs(changes[i]).argmax())
        rows[int(i)] = dict(tv=float(tv[i]/DRAWS), different_draws=int(differences[i]),
                            probability=float(differences[i]/DRAWS), witness=witness, picks=picks,
                            most_changed_action=j, delta_probability=float(changes[i, j]/DRAWS))
    return dict(changed=len(rows), mean_tv=float(tv.mean()/DRAWS),
                expected_changes=float(differences.sum()/DRAWS),
                mean_probability=float(differences.mean()/DRAWS),
                max_probability=float(differences.max()/DRAWS)), rows


def scores(output, n, width, temperature):
    # stock_upload.Primary.forward trims to the largest live menu *before*
    # arena._decide scales logits and applies log_softmax. Mirror the
    # strided CPU readback for recorded training. Only the trailing width
    # of the history matters here, since the sampler reads just the menu.
    logits = output[0][:n, :width].float()
    if temperature != 1.:
        return (logits/temperature).log_softmax(dim=-1).cpu().numpy()
    logp = logits.log_softmax(dim=-1)
    frame = torch.cat((logp, output[1][:n, None], output[3][:n]), dim=1)
    return frame.cpu().numpy()[:, :width]


def drift(outputs, actions, n, sides):
    legal = actions[:n, :, 1].cpu().numpy() != 0
    lengths = legal.sum(axis=1)
    require(len(sides) == n and set(sides) <= {0, 1} and (lengths > 0).all()
            and np.array_equal(legal, np.arange(legal.shape[1]) < lengths[:, None]),
            'Invalid actor seats or non-contiguous menu')
    result = dict(live=n, voluntary=int((lengths > 1).sum()), rows={})
    rows = result['rows']
    for key, index in (('logit', 0), ('value', 1), ('belief', 2), ('memory', 3)):
        values = [x[index][:n].cpu().numpy() for x in outputs]
        if index == 0:
            values = [np.where(legal, v, 0.) for v in values]
        delta = np.abs(values[0]-values[1]).reshape(n, -1).max(axis=1)
        for i in np.flatnonzero(delta):
            rows.setdefault(int(i), {})[key] = float(delta[i])
    for label, temperature in (('training', 1.), ('eval_temperature', .6)):
        menus = [scores(out, n, int(lengths.max()), temperature) for out in outputs]
        summary, changed = distributions(*menus)
        result[label] = dict(summary, temperature=temperature)
        for i, details in changed.items():
            rows.setdefault(i, {})[label] = details
    for i, row in rows.items():
        row.update(seat=('corp', 'runner')[sides[i]], legal=int(lengths[i]))
    return result


def report(path, checkpoint, frame=None):
    for module, pin in ((graph, BENCH), (graph.model, MODEL)):
        require(sha256(Path(module.__file__).read_bytes().replace(b'\r\n', b'\n')).hexdigest() == pin,
                'Changed graph or model source')
    read, compare = graph.read, graph.compare
    reports = {}

    def frames(source, pin):
        for k, n, inputs in read(source, pin):
            if frame is not None and k != frame:
                continue
            rows = {}
            sides = inputs[0][:n, 0].tolist()

            def observe(outputs, actions, count):
                check = compare(outputs, actions, count)
                seed = (1084, 1085)[len(rows)]
                require(count == n, 'Different graph inputs')
                rows[seed] = dict(check=check, **drift(outputs, actions, n, sides))
                return check

            with patch.object(graph, 'compare', observe):
                yield k, n, inputs
            require(len(rows) == 2, 'Incomplete graph comparison')
            reports[k] = rows

    # Use the original capture, route verification and hidden-state checks.
    # Timing under these extra probes is discarded.
    with patch.object(graph, 'read', frames):
        info = graph.bench(path, FRAMES, checkpoint, repeats=1)
    require(reports and reports.keys() == info['frames'].keys(), 'Missing requested frame')
    return dict(device=info['device'], torch=info['version'], numpy=np.__version__,
                draws=DRAWS, sampler=SAMPLER, exploration_mix=0., frames=reports)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('path', type=Path)
    parser.add_argument('checkpoint', type=Path)
    parser.add_argument('--frame', type=int, choices=graph.FRAMES)
    print(json.dumps(report(**vars(parser.parse_args())), allow_nan=False))
