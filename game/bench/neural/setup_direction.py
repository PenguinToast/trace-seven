"""E1429. Do gradients from a whole setup turn help on other openings?

Run from operator game/ with the E1373 archives and CPU environment.
Fit and score on disjoint registration indices. The five suffix simulations
share a prefix and challenger. Average them within registration.
"""
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_direction as study
import opening_pairs
import plan_fit

LABELS = ('gae', 'one', 'two', 'terminal')
PHASES = ('first', 'later', 'whole')


def paired(m):
    """Anchor on A, expanding only the B minus A contrast under its proposal."""
    a, b = m.values.mean(0)
    return a + m.p[m.b]/m.u*(b-a)


def positions(game, turn, i, target, root):
    active = np.flatnonzero((game == i) & (turn >= target))
    require(bool(len(active)) == bool(root), 'Inconsistent menu coverage')
    if not root:
        return None, None
    k = active[0]
    require(turn[k] == root['turn'], 'Different fork clock')
    return k, np.flatnonzero((game == i) & (turn == target-1))


def prefix(folder, slot, menus):
    visible = study.fork_control.paired.visible
    path, pins, roots = visible.source(folder, slot)
    raw = visible.checked(path/'features.npy', pins['features.npy'])
    z = np.load(BytesIO(raw), allow_pickle=False).astype(float)
    raw = visible.checked(folder/f'plan-features-e1232-{slot}.npz', plan_fit.PINS[slot])
    with np.load(BytesIO(raw), allow_pickle=False) as f:
        d = {k: f[k] for k in f}
    require(json.loads(d['meta'].item())['slot'] == slot and len(menus) == study.N, 'Wrong learner')
    off = np.r_[0, d['n'].cumsum()]
    require(off[-1] == len(d['mass']) == len(d['feature']), 'Incomplete features')
    at = used = different = 0
    updates = np.zeros((len(PHASES), len(LABELS), 192))
    fisher = np.zeros((192, 192))
    played = []
    for i, (m, r) in enumerate(zip(menus, roots, strict=True)):
        k, prior = positions(d['game'], d['turn'], i, opening_pairs.target(slot, i), r)
        require((m is None) == (r is None), 'Wrong root')
        if r is None:
            continue
        # E1232 terminal is the signed outcome minus that menu's value.
        # Recover the outcome at the aligned fork, then undo it on the
        # prefix. The original outcome never enters a paired residual.
        end = d['terminal'][k]+r['value']
        idx = slice(off[k], off[k+1])
        width = len(m.p)
        require(len(prior) and r['turn'] == opening_pairs.target(slot, i)
                and d['n'][k] == width and abs(abs(end)-1) < 1e-5
                and np.max(abs(d['mass'][idx]-m.p)) < 3e-6
                and np.max(abs(d['feature'][idx]-z[at:at+width])) <= .002, 'Unmatched prefix')
        at += width
        if i not in study.TRAIN:
            continue
        played.append(i)
        outcome = np.sign(end)
        target = paired(m)
        for t, j in enumerate(prior):
            idx = slice(off[j], off[j+1])
            p, x = d['mass'][idx].astype(float), d['feature'][idx].astype(float)
            action = d['logged'][j]
            v = outcome-float(d['terminal'][j])
            require(-1.00001 <= v <= 1.00001 and p.sum() == 1 and 0 <= action < len(p), 'Invalid setup')
            # The executed prefix is the GPU trace, even when a CPU
            # reconstruction of the same uniform lands on another move.
            different += int(action != d['selected'][j])
            x -= p@x
            y = np.r_[float(d['advantage'][j])/2, target-(v+1)/2]
            updates[int(t != 0)] += y[:, None]*x[action]
            fisher += (x.T*p)@x
            used += 1
    require(at == len(z) and len(played) and used > len(played), 'Missing decision rows')
    updates[2] = updates[0]+updates[1]
    size = np.einsum('...i,ij,...j->...', updates, fisher/used, updates)
    require(np.isfinite(size).all() and (size > 0).all(), 'Invalid update')
    # Same logit RMS on the common fit prefixes. No held-state scaling.
    return updates*(study.RMS/np.sqrt(size))[..., None], (len(played), used, different)


def score(folder, slot, menus):
    moves, inventory = prefix(folder, slot, menus)
    gain = np.zeros((len(study.HELD), *moves.shape[:2], 2))
    peak = found = 0
    for j, i in enumerate(study.HELD):
        if menus[i] is None:
            continue
        w, moved, ratio = study.gains(menus[i], moves.reshape(-1, 192))
        gain[j] = np.stack((w, moved), axis=1).reshape(gain[j].shape)
        peak = max(peak, float(ratio.max()))
        found += 1
    return gain, (*inventory, found), peak


def report(folder):
    scores = [score(folder, slot, menus) for slot, menus in enumerate(study.sustain(folder))]
    require(len(scores) == 4, 'Incomplete field')
    data = 100*np.stack([s[0] for s in scores])
    n = len(study.HELD)
    weights = np.random.default_rng(1429).multinomial(n, np.full(n, 1/n), 10000)
    def estimate(x):
        y = x.mean(0)
        return dict(pp=float(y.mean()), paired95=np.quantile(weights@y/n, [.025,.975]).tolist(),
                    learners=x.mean(1).tolist())
    comparisons = {}
    for k, phase in enumerate(PHASES):
        for h, label in enumerate(LABELS):
            comparisons[phase+'_'+label] = dict(**estimate(data[:, :, k, h, 0]),
                                                moved=float(data[:, :, k, h, 1].mean()))
    for name, k, h in (('gae', 2, 0), ('first', 0, 2), ('later', 1, 2), ('one', 2, 1)):
        comparisons['whole_two_minus_'+name] = estimate(data[:, :, 2, 2, 0]-data[:, :, k, h, 0])
    return dict(inventory=np.sum([s[1] for s in scores], axis=0).tolist(),
                peak=max(s[2] for s in scores), scores=comparisons)


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve(strict=True)), sort_keys=True, allow_nan=False))
