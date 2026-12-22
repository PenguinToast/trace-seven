"""E1424. Estimate the effect of sticking to a goal for every main choice.

Run goal_window.py with E1423's inputs. A window gets one intervention,
starting from the actual archived history. No change to later windows.
"""
from copy import deepcopy
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import goal_delta as gd


@torch.inference_mode()
def log_ratios(net, z, mass, phase, selected):
    """Tilt probabilities of the actual 24-bit draw intervals, not GPU choices.

    The GPU action emitted for a draw remains exactly as logged. Use the
    CPU partition spanning that draw even if the GPU crossed a boundary.
    """
    require(mass.shape == z.shape[:2] and selected.shape == phase.shape == (len(z),)
            and (mass >= 0).all() and (mass.double().sum(1) == 1).all()
            and (selected >= 0).all() and (selected < mass.size(1)).all()
            and ((phase == 0) | (phase == 1)).all(), 'Invalid conditional draws')
    ix = torch.arange(len(z))
    require((mass[ix, selected] > 0).all(), 'Empty random interval')
    base = mass.double().log()
    logp = net(z.double(), base, phase)
    return (logp[ix, selected] - base[ix, selected, None]).numpy()


def paths(s, net, *, fitting=False):
    """Collect cumulative ratios separately by turn, with unit mass for an absent turn."""
    rows_for_split = np.flatnonzero(s.train[s.group]) if fitting else s.check
    net = deepcopy(net).double()
    n = s.data['n']
    first = np.r_[0, np.cumsum(n)[:-1]]
    choice = s.data['chosen']
    logs = []
    for rows in np.array_split(rows_for_split, (len(rows_for_split)+255)//256):
        z, _, phase = s.batch(rows)
        offset = np.arange(z.shape[1])
        valid = offset < n[rows, None]
        at = np.where(valid, first[rows, None]+offset, 0)
        mass = torch.from_numpy(np.where(valid, s.data['p'][at], 0.))
        logs.append(log_ratios(net, z, mass, phase, torch.from_numpy(choice[rows]).long()))
    ratios = np.concatenate(logs)
    group, phase = s.group[rows_for_split], s.phase[rows_for_split]
    positions = np.flatnonzero(np.r_[True, np.diff(group) != 0])
    require(np.array_equal(rows_for_split[positions], s.roots[s.train == fitting]) and not phase[positions].any(),
            'Split or unordered windows')
    summed = np.stack([np.add.reduceat(ratios*(phase == i)[:, None], positions, axis=0)
                       for i in (0, 1)])
    weights = np.exp(np.concatenate([ratios[positions][None], summed]))
    require(np.isfinite(weights).all() and (weights > 0).all(), 'Invalid trajectory weight')
    return weights


def estimates(weights, loss, visible):
    """Expected reduction in squared distance from matching a uniform request.

    Keep the same execution distribution in the blind arm by drawing the
    requested code independently. New movement excludes the opening-to-+1
    displacement. Unobserved endpoints make zero contribution in both arms.
    """
    click, early, late = weights
    require(loss.shape == (len(click), 3, gd.CODES) and visible.shape == (len(click), 2)
            and click.shape == early.shape == late.shape == (len(click), gd.CODES),
            'Missing goal or phase')
    eligible = np.c_[visible, visible.all(1)]
    centered = (loss.mean(2, keepdims=True)-loss)*eligible[..., None]
    def gain(w, j):
        # Centering w also makes no steering exactly zero for equal probabilities.
        return ((w - w.mean(1, keepdims=True))*centered[:, j]).mean(1)
    kept = early*late
    redraw = early*late.mean(1, keepdims=True)
    independent_first = early.mean(1, keepdims=True)*late
    within = gain(early-click, 0)
    return {
        'opening': gain(click, 0), 'whole_turn': gain(early, 0), 'later_clicks': within,
        'two_turns': gain(kept, 1), 'redraw': gain(redraw, 1),
        'carry': gain(kept-redraw, 1), 'carry_new_movement': gain(kept-redraw, 2),
        'interaction': gain(kept-redraw-independent_first, 2),
    }


def diagnostics(weights):
    _, early, late = weights
    w = early*late
    return dict(mean=w.mean(0).tolist(), maximum=w.max(0).tolist(),
                effective=(w.sum(0)**2/(w*w).sum(0)).tolist(),
                independent=float((early.mean(1)*late.mean(1)).mean()))


def centered_check(s, weights):
    """Remove outcome availability as a source of code-specific distance offsets.

    Replace unavailable movement by the fit mean. Subtract that mean from
    every path. Constant goal norms then cancel exactly in expectation.
    """
    _, early, late = weights
    base = s.delta/s.scale
    z = s.centers
    rescale = s.scale[0]/s.scale[1]
    cases = [
        (early, base[:, 0], z[:, 0], s.seen[:, 0]),
        (early*late, base[:, 1], z[:, 1], s.seen[:, 1]),
        (early*(late-late.mean(1, keepdims=True)), base[:, 1]-base[:, 0]*rescale,
         z[:, 1]-z[:, 0]*rescale, s.seen.all(1)),
    ]
    estimates, fields = {}, {}
    for k, (w, observed, code, valid) in zip(('first', 'second', 'continuation'), cases, strict=True):
        center = observed[s.train & valid].mean(0)
        movement = (observed[~s.train]-center)*valid[~s.train, None]
        parts = 2*(w@(code-code.mean(0)))*movement/(gd.CODES*code.shape[1])
        estimates[k] = parts.sum(1)
        fields[k] = parts.mean(0).tolist()
    return dict(fields=fields, estimates=gd.summarize(s.keys[s.roots[~s.train]], estimates))


def report(folder):
    s = gd.prepare(folder)
    # The held outcomes are irrelevant to the intervention probabilities.
    arms = [paths(s, net) for net in s.nets]
    keys = s.keys[s.roots[~s.train]]
    visible = s.seen[~s.train]
    loss = gd.distances(s.delta[~s.train], s.centers, s.scale)
    actual, shuffle = [estimates(w, loss, visible) for w in arms]
    diff = {k: actual[k]-shuffle[k] for k in actual}
    valid = np.c_[visible, visible.all(1)]
    return dict(windows=len(keys), visible=valid.sum(0).tolist(),
                centered_check=centered_check(s, arms[0]),
                mismatches=int((s.data['chosen'][s.check] != s.logged[s.check]).sum()),
                original_cost=(loss.mean(2)*valid).mean(0).tolist(),
                diagnostics=[diagnostics(w) for w in arms],
                goal=gd.summarize(keys, actual), shuffle=gd.summarize(keys, shuffle),
                difference=gd.summarize(keys, diff))


if __name__ == '__main__':
    print(json.dumps(report(Path('.neural').resolve()), sort_keys=True, allow_nan=False))
