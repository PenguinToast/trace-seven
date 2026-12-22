"""E1371. Spend a second continuation on half of the available Runner menus.

Run fork_allocation.py from operator game/ with CPU Torch and one BLAS
thread. No model loads or simulator calls. E1337 has recorded row clocks.
E1336 only measures the projected saving per extra fork, not per row.
"""
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_control as control
from span_window import _bind
import stratified_score as direct


PINS = (
    '53cbd38ff005a41856379b8a9e136a0c6526a1005ad4c4e2d16b151358bf603d',
    'e74b69bcc694b31a5433d6d2852ac7379849a9436910ea991eeaf1592344fcde',
    '81a464eb26fe50acc8cc1cb515bbc1c5c54f29fbabfd2cb117c317cbacbd6bfc',
    '47d4b3e8c448cd39bf80caddf36add5843745689466fd7175bad0e8bcf7a2722',
)
LAYERS = ('logits', 'readout')
RULES = ('mass', 'distance')
LANES = ('A0', 'A1', 'B0', 'B1')


def priority(logits, features):
    """Only the pre-action menu, never the sampled challenger or its trajectory."""
    require(logits.ndim == 1 and len(logits) == len(features) > 1 and features.ndim == 2
            and np.isfinite(logits).all() and np.isfinite(features).all(), 'Bad opening')
    a = logits.argmax()
    p = np.exp(logits-logits[a])
    p /= p.sum()
    # p(A)*(1-p(A)) times E_b[||zA-zb||^2] for b drawn from the complement.
    return p[a]*(1-p[a]), p[a]*(p @ ((features-features[a])**2).sum(1))


def menus(roots, features):
    scores = np.zeros((len(roots), 2))
    offset = 0
    for i, root in enumerate(roots):
        if root:
            end = offset + len(root['scores'])
            scores[i] = priority(np.asarray(root['scores'], float), features[offset:end])
            offset = end
    require(offset == len(features), 'Extra action readouts')
    return scores


def ascent(folder):
    for slot, pin in enumerate(PINS):
        # Reuse the authenticated E1337 scorer and its clocks. Capture only
        # menu inputs from the same verification pass, including all roots.
        def capture(path, learner, sha):
            roots, features, arms = direct.verify(path, learner, sha)
            scores[:] = menus(roots, features)
            active[:] = list(map(bool, roots))
            return roots, features, arms

        scores = np.empty((direct.N, 2))
        active = np.empty(direct.N, bool)
        energy, work, count, _ = _bind(direct.sample, verify=capture)(folder, slot, pin)
        require(active.sum() == count and work[:, 5].sum() > 0, 'Missing Ascent costs')
        # Each arm length through the second opening is observed. Average
        # over which action would be live, using its original stratum mass.
        yield active, scores, energy[:, :, 1, :2], work[:, 5]


def sustain(folder):
    # The last two draws share E1337's visible-action coupling. There are
    # no bootstrap ticks in these earlier archives. Charge one fork per root.
    index, _, active, contrast, scores, _, _ = control.paired.load(folder, control.draws.PINS)
    require(len(index) == 4*direct.N and active.sum() == 1675, 'Wrong Sustain schedules')
    for slot in range(4):
        path, pins, roots = control.paired.visible.source(folder, slot)
        raw = control.paired.visible.checked(path/'features.npy', pins['features.npy'])
        z = np.load(BytesIO(raw), allow_pickle=False).astype(float)
        energy = np.zeros((direct.N, 2, 2))
        offset = 0
        for i, root in enumerate(roots):
            j = slot*direct.N+i
            require(bool(root) == bool(active[j]), 'Changed root')
            if not root:
                continue
            actions = root['actions']
            p, u, v = control.proposal(np.asarray(root['scores']), actions)
            options = z[offset:offset+len(p)]
            offset += len(p)
            require(np.array_equal(options[actions[0]]-options[actions[1]], contrast[j]), 'Changed readout')
            y = scores[-2:, j, :, 1:2]-(root['value']+1)/2
            for layer, x in enumerate((np.eye(len(p)), options)):
                # Weight both moments by v/u. The difference now equals
                # (v/u)*p(A)*(1-p(A))*||gA-gB||^2 on each sampled pair.
                moments = control.energy(p, actions, v, v, x, y)
                energy[i, layer] = (v/u)*moments[:, 0, :2].mean(0)
        mask = np.asarray(list(map(bool, roots)))
        yield mask, menus(roots, z), energy, mask.astype(float)


def select(score, counts):
    """Top floor(n/2) eligible roots per learner, reranked on every resample."""
    order = np.argsort(-score, kind='stable')
    ranked = counts[:, order]
    left = ranked.sum(1, keepdims=True)//2 - ranked.cumsum(1)
    chosen = np.empty_like(counts)
    chosen[:, order] = np.clip(left+ranked, 0, ranked)
    return chosen


def totals(score, energy, cost, counts):
    """Per resample and layer. Costs affect the random comparator only."""
    chosen = select(score, counts)
    ordinary, paired = energy.transpose(2, 0, 1)
    gain = ordinary-paired
    require(np.isfinite(energy).all() and (gain >= -1e-10).all()
            and np.isfinite(cost).all() and (cost >= 0).all(), 'Invalid conditional moments')
    full, used = counts @ cost, chosen @ cost
    require((full > 0).all(), 'Missing paired work')
    all_gain = counts @ gain
    # Thin independently at the same expected row cost in each learner.
    random_gain = all_gain*(used/full)[:, None]
    return np.column_stack((full, used, counts @ ordinary, all_gain, chosen @ gain, random_gain))


def summarize(data):
    full, used = data[0, :2]
    result = dict(full_cost=float(full), selected_cost=float(used), cost_share=float(used/full))
    for i, name in enumerate(LAYERS):
        ordinary, all_gain, chosen, random = data[:, 2+i::2].T
        require((ordinary > 0).all() and (all_gain > 0).all(), 'No gradient variation')
        lift = 100*(chosen-random)/all_gain
        result[name] = dict(capture=float(chosen[0]/all_gain[0]),
                            random=float(random[0]/all_gain[0]), lift_pp=float(lift[0]),
                            interval=np.quantile(lift[1:], [.025, .975]).tolist(),
                            moment_ratio=dict(full=float(1-all_gain[0]/ordinary[0]),
                                              selected=float(1-chosen[0]/ordinary[0]),
                                              random=float(1-random[0]/ordinary[0])))
    return result


def evaluate(rows):
    n = direct.N
    weights = np.vstack((np.ones(n, int), np.random.default_rng(1371).multinomial(n, np.full(n, 1/n), 10000)))
    sums = {}
    records = {}
    for learner, (active, scores, energy, cost) in zip(LANES, rows, strict=True):
        count = int(active.sum())
        record = records[learner] = dict(active=count, selected=count//2)
        # Hold learner and suffix draws together by physical registration.
        for j, rule in enumerate(RULES):
            data = totals(scores[active, j], energy[active], cost[active], weights[:, active])
            sums[rule] = sums.get(rule, 0)+data
            record[rule] = summarize(data)
    return dict(learners=records, pooled={k: summarize(v) for k, v in sums.items()})


if __name__ == '__main__':
    folder = Path('.neural').resolve(strict=True)
    print(json.dumps(dict(ascent_rows=evaluate(ascent(folder)), sustain_forks=evaluate(sustain(folder))),
                     sort_keys=True, allow_nan=False))
