"""E916. Estimate local directional slopes from unseen midpoint decisions.

Consume the temporary drift_capture.py table and its independent printed SHA.
All figures are diagnostics for frozen policies at unit training temperature.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from drift_capture import AGE, COLUMNS, GAMES
from future_objective import require
from paired_credit import advantage
from relay_rule import ENTROPY, MID, SEEDS, TREATMENT


def sums(data, side):
    """One independent time series per seat and game, even on singleton gaps."""
    require(data.ndim == 2 and data.shape[1] == len(COLUMNS) and np.isfinite(data).all()
            and (data[:, :5] == np.trunc(data[:, :5])).all() and (data[:, 2] >= 0).all()
            and (data[:, 3] > 1).all() and np.isin(data[:, 4], [-1, 1]).all()
            and (abs(data[:, 5]) <= 1).all() and np.isin(data[:, 1], [0, 1]).all()
            and np.isin(data[:, 0], GAMES).all(), 'Malformed score table')
    games = []
    for game in GAMES:
        rows = data[data[:, 0] == game]
        own = rows[rows[:, 1] == side]
        require(len(own) and np.all(np.diff(own[:, 2]) > 0)
                and np.all(rows[:, 4]*(1-2*rows[:, 1]) == rows[0, 4]*(1-2*rows[0, 1])),
                'Missing seat, conflicting outcome or changed order')
        target = own[0, 4]
        value = own[:, 5]
        # Score and sharpening are already centered before choosing the logged index.
        d = own[:, 6:8]
        games.append([len(own), *own[:, 8:].sum(0), *d.sum(0),
                      *(advantage(value, target) @ d), *((target-value) @ d)])
    return np.array(games)


def project(games, draws):
    """Full next-update slopes and residuals after removing one scale per seat/policy.

    Refit the nuisance slope in each whole-registration resample.
    Normalize each lane separately to avoid overweighting longer trajectories.
    """
    totals = draws @ games
    n, mm, ms, ss = totals[:, :4].T
    require(np.all(n > 0) and np.all(mm > 0) and np.all(ss > 0)
            and np.all(ms*ms <= mm*ss+1e-8), 'Undefined score direction')
    scale = ms/ss
    bonus = -1000*ENTROPY*ms/n
    out = dict(rms=np.sqrt(mm/n), scale=scale, share=ms*scale/mm, entropy=bonus)
    for i, key in enumerate(('score', 'actor', 'terminal')):
        pair = totals[:, 4+2*i:6+2*i]
        out[key] = 1000*pair[:, 0]/n
        out[key+'_residual'] = 1000*(pair[:, 0]-scale*pair[:, 1])/n
    out['actor_bonus'] = out['actor']+bonus
    return out


def summarize(lanes, groups):
    """The same registration draw indexes all policies and both seats."""
    result = {}
    for name, ids in groups.items():
        effects = {}
        for key in lanes[0]:
            x = np.mean([lanes[j][key] for j in ids], axis=0)
            effects[key] = [float(x[0]), *np.quantile(x[1:], [.025, .975]).tolist()]
        result[name] = effects
    return result


def report(path, pin):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed E916 table')
    n = len(GAMES)
    boot = np.random.default_rng(916).multinomial(n, np.full(n, 1/n), size=4000)
    draws = np.vstack((np.ones(n, dtype=int), boot))
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        proofs = json.loads(data['receipts'].item())
        names = [(j, i) for j in SEEDS for i in (0, 1)]
        require(AGE == MID == 120 and tuple(data['columns']) == COLUMNS and len(proofs) == len(names)
                and len({r['marker'] for r in proofs}) == len(names)
                and len({r[k] for r in proofs for k in ('origin', 'behavior')}) == 8,
                'Wrong study or repeated checkpoint')
        for (name, i), proof in zip(names, proofs, strict=True):
            require((proof['job'], proof['update']) == (name, f'lane{i}/{AGE:04d}')
                    and proof['counts']['recovered'] == 0, 'Changed learner or replay')
        groups = {'all': range(4), 'base': [k for k, (j, i) in enumerate(names) if i != TREATMENT[j]],
                  'fast': [k for k, (j, i) in enumerate(names) if i == TREATMENT[j]]}
        result = {}
        for side, seat in enumerate(('corp', 'runner')):
            arrays = [sums(data[f'lane{i}'], side) for i in range(4)]
            lanes = [project(x, draws) for x in arrays]
            result[seat] = dict(counts=[int(x[:, 0].sum()) for x in arrays],
                                lanes=[{k: float(v[0]) for k, v in lane.items()} for lane in lanes],
                                **summarize(lanes, groups))
    return result


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('table', type=Path)
    cli.add_argument('sha256')
    args = cli.parse_args()
    print(json.dumps(report(args.table, args.sha256), allow_nan=False))
