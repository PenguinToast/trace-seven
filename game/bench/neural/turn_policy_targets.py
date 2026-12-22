"""Two horizons of future Runner decisions, computed only for offline learning.

Use E1232's observed games as training inputs. The matched E1238 and later
paired trajectories are read separately for scoring, never for the fit.
"""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import menu_context_value as menu

panel = menu.panel
N = 430
VOCAB = np.array([1, 2, 3, 4, 8, 17])


def windows(game, turn, moves):
    """Strictly later this round and exactly next round. Absence counts zero."""
    require(game.ndim == 1 and len(game) and game.shape == turn.shape
            and moves.ndim == 2 and len(moves) == len(game) and np.isfinite(moves).all()
            and (np.diff(game) >= 0).all() and (turn > 0).all()
            and ((game[1:] > game[:-1]) | (turn[1:] >= turn[:-1])).all(), 'Unordered histories')
    result = np.empty((len(game), 2, moves.shape[1]))
    starts = np.flatnonzero(np.r_[True, game[1:] != game[:-1]])
    for lo, hi in zip(starts, np.r_[starts[1:], len(game)], strict=True):
        t = turn[lo:hi].astype(np.int64)
        end, after = np.searchsorted(t, t[None, :] + np.array([[1], [2]]))
        total = np.zeros((len(t)+1, moves.shape[1]))
        np.cumsum(moves[lo:hi], axis=0, dtype=float, out=total[1:])
        result[lo:hi, 0] = total[end]-total[1:]
        result[lo:hi, 1] = total[after]-total[end]
    return result


def messages(n, kind, p, logged, selected):
    """The observed draw bucket and the actual GPU action can differ."""
    start = np.r_[0, n.cumsum()[:-1]]
    require(n.ndim == 1 and len(n) and np.all(n > 1)
            and kind.shape == p.shape == (n.sum(),) and np.isin(kind, VOCAB).all()
            and logged.shape == selected.shape == n.shape
            and np.all((logged >= 0) & (logged < n) & (selected >= 0) & (selected < n))
            and (p >= 0).all() and (p[start+selected] > 0).all()
            and np.all(np.add.reduceat(p.astype(float), start) == 1.), 'Invalid behavior menu')
    category = np.searchsorted(VOCAB, kind)
    unit = np.eye(len(VOCAB))
    mass = np.add.reduceat(p[:, None]*unit[category], start, axis=0)
    actual = unit[category[start+logged]]
    # This control has conditional mean zero under the reconstructed bins.
    # Keep the logged path, even when CPU rounding changed the chosen bucket.
    return actual, mass, actual + mass - unit[category[start+selected]]


def training(folder):
    """One logged action and its own menu context. No distant state enters x."""
    data, _, targets, logged, residual = panel.ordinary.dataset(folder)
    raw = regular(folder/menu.capture.FILE).read_bytes()
    require(sha256(raw).hexdigest() == menu.PIN, 'Different E1330 observations')
    with np.load(BytesIO(raw), allow_pickle=False) as f:
        state, actions, roots = (f[k] for k in ('state', 'actions', 'roots'))
    n, game, turn = (data[k] for k in ('n', 'game', 'turn'))
    offset = np.r_[0, n.cumsum()]
    require(state.shape == (len(n), menu.STATE) and np.array_equal(state[:, 0], turn)
            and actions.shape == (offset[-1], menu.WIDTH-menu.STATE) and len(n) == 101816
            and np.array_equal(np.unique(game), np.arange(4*N)), 'Different menu order')
    actual, soft, adjusted = messages(n, actions[:, 0], data['p'], logged, data['chosen'])
    y = windows(game, turn, np.column_stack((actual, soft, adjusted)))
    observed, expected, corrected = np.split(y, 3, axis=2)
    require(np.all(observed.sum(-1) == expected.sum(-1))
            and np.all(observed.sum(-1) == corrected.sum(-1)), 'Changed future window size')
    # Bound memory by reducing each contiguous chunk of legal actions.
    means = np.empty((len(n), 192), dtype=np.float32)
    for i in range(0, len(n), 1024):
        j = min(i+1024, len(n))
        cut = slice(offset[i], offset[j])
        means[i:j] = np.add.reduceat(data['p'][cut, None]*data['z'][cut], offset[i:j]-offset[i], axis=0)
    chosen = offset[:-1]+logged
    x = np.column_stack((data['z'][chosen], state, actions[chosen])).astype(np.float32)
    training_set = dict(match=data['match'], game=game, turn=turn, residual=residual,
                        x=torch.from_numpy(x), mean=torch.from_numpy(means),
                        two=torch.from_numpy(targets['two']).float(),
                        observed=observed, expected=expected, corrected=corrected)
    changed = np.count_nonzero(logged != data['chosen'])
    kind_change = np.count_nonzero(actions[chosen, 0] != actions[offset[:-1]+data['chosen'], 0])
    require(len(roots) == 1675 and np.all(np.diff(roots) > 0), 'Changed held menus')
    return training_set, (game[roots], n[roots], state[roots], actions, offset[roots]), [int(changed), int(kind_change)]


def paired(folder, layout):
    """Authenticate candidate features, observed counts and all five terminal pairs."""
    refs = panel.paired
    ids, widths, state, actions, starts = layout
    entries, moves, features, probabilities = panel.query.queries(folder, refs.visible.PINS, include_fit=True)
    require(entries == list(zip(ids//N, ids%N, strict=True)) and torch.allclose(
        probabilities.sum(1), torch.ones(len(entries))), 'Unmatched root features')
    query = torch.arange(len(ids))[:, None]
    chosen = actions[starts[:, None]+moves.numpy()]
    x = torch.cat((features[query, moves], torch.from_numpy(state).float()[:, None].expand(-1, 2, -1),
                   torch.from_numpy(chosen).float()), dim=-1)
    mean = menu.atoms.means(features, probabilities)[:, None]
    shots, counts, lengths = [], [], []
    for slot, pin in enumerate(refs.visible.PINS):
        sample = refs.original.sample(folder, slot, pin)
        slot_shots, slot_counts = [], []
        for _, _, roots, arms, data in refs.sources(folder, slot, panel.PINS[slot::4]):
            wins = refs.delayed_state.outcomes(arms)
            if not slot_shots:
                require(np.array_equal(wins, [r[2] for r in sample]) and
                        np.array_equal(data['active'], [r[3] for r in sample])
                        and np.array_equal(np.flatnonzero(data['active'])+slot*N, ids[ids//N == slot])
                        and np.array_equal(data['kinds'][data['active']], chosen[ids//N == slot, :, 0]),
                        'Changed candidate identity')
                lengths.extend(len(r['scores']) for r in roots if r)
            c = data['counts'][..., VOCAB]
            require(c.sum() == len(data['events']), 'Unrecognized future action')
            slot_counts.append(c[:, 0].astype(float)-c[:, 1])
            slot_shots.append(wins[:, 0].astype(int)-wins[:, 1])
        counts.append(np.stack(slot_counts))
        shots.append(np.stack(slot_shots))
    gaps = np.concatenate(shots, axis=1)
    changes = np.concatenate(counts, axis=1)
    missing = np.ones(4*N, dtype=bool)
    missing[ids] = False
    require(np.array_equal(widths, lengths) and gaps.shape == (5, 4*N) and not gaps[:, missing].any()
            and changes.shape == (5, 4*N, 2, len(VOCAB)) and not changes[:, missing].any(),
            'Different paired games')
    return dict(ids=ids, x=x, mean=mean, kind=chosen[..., 0], changes=changes[:, ids], wins=gaps[:, ids])
