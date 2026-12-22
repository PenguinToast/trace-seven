"""E1320. Hold minus Redraw on matched natural Runner games.

The caller authenticates the frozen policies, ordered registrations and
referee outputs. Both Grouped fits and all three opponents stay together
when resampling a physical matchup. Only Hold contributes mechanism totals.
"""
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from response_grid import _summaries, resample, support


FITS = ('original', 'repeat')
FIELD = ('medium', 'guarded', 'hard')
ARMS = tuple(fit+'-'+mode for fit in FITS for mode in ('hold', 'redraw'))
SIZE, DRAWS = 144, 10_000


def _index(rows):
    games = {}
    for row in rows:
        i, rival, arm = row['index'], row['corp'], row['arm']
        key = i, rival, arm
        require(type(i) is int and 0 <= i < SIZE and rival in FIELD and arm in ARMS
                and key not in games, 'Unknown or repeated game')
        require(row['winner'] in ('runner', 'corp') and type(row['steps']) is int and row['steps'] > 0
                and isinstance(row['trace'], str) and row['trace'], 'Invalid terminal result')
        law = row['law']
        n, crossed, windows = law['next'], law['crossed'], law['windows']
        require(all(type(x) is int and x >= 0 for x in (n, crossed, windows))
                and crossed <= min(n, windows) and bool(n) == bool(crossed)
                and n+windows <= row['steps'], 'Invalid plan counts')
        ratio, tv, kl = law['ratio'], law['tv'], law['kl']
        require(all(type(x) in (float, int) and np.isfinite(x) for x in (ratio, tv, kl))
                and 0 <= tv <= n+1e-6 and kl >= 0
                and (n or (tv == kl == 0 and abs(ratio) < 1e-9)), 'Invalid second-turn law')
        games[key] = row
    require(len(games) == SIZE*len(FIELD)*len(ARMS), 'Incomplete paired grid')
    return games


def _panel(keys, draws, games, fits, rivals):
    pairs = [(games[i, rival, fit+'-hold'], games[i, rival, fit+'-redraw'])
             for i in range(SIZE) for fit in fits for rival in rivals]
    changed = 0
    for hold, redraw in pairs:
        if hold['trace'] == redraw['trace']:
            require(hold['steps'] == redraw['steps'] and hold['winner'] == redraw['winner'],
                    'Identical play changed outcome')
        else:
            require(hold['law']['next'] and redraw['law']['next'], 'Diverged before any second turn')
            changed += 1

    wins = np.array([[g['winner'] == 'runner' for g in pair] for pair in pairs], dtype=float)
    direct = wins[:, 0]-wins[:, 1]
    # E1313. Each path gives log(P_hold / P_redraw), even on Redraw.
    # Sum both contributions so the mixture denominator cancels.
    z = np.tanh(.5*np.array([[g['law']['ratio'] for g in pair] for pair in pairs]))
    weighted = (z*(wins-.5)).sum(1)
    excess = z.sum(1)
    effects = dict(direct=direct, weighted=weighted, weighted_minus_direct=weighted-direct, excess=excess)
    by_deal = {name: values.reshape(SIZE, -1).mean(1) for name, values in effects.items()}
    held = {name: sum(h['law'][name] for h, _ in pairs) for name in ('windows', 'crossed', 'next', 'tv', 'kl')}
    held.update(tv_pct=100*held['tv']/held['next'] if held['next'] else None,
                nats_per_game=held['kl']/len(pairs))
    return dict(pairs=len(pairs), wins=dict(hold=int(wins[:, 0].sum()), redraw=int(wins[:, 1].sum())),
                added=int((direct == 1).sum()), lost=int((direct == -1).sum()), changed=changed,
                effects=_summaries(keys, draws, by_deal), held=held,
                z=dict(rms=float(np.sqrt(np.square(z).mean())), maximum=float(abs(z).max()),
                       center0_pp=float(100*(weighted+.5*excess).mean()),
                       center1_pp=float(100*(weighted-.5*excess).mean())))


def compare(keys, rows):
    """Direct Runner win difference is primary. Weighted effects assume marginal game laws."""
    require(len(keys) == SIZE and support.digest(sorted(keys)) == support.GRID, 'Changed deck families')
    games = _index(rows)
    draws = resample(keys, draws=DRAWS)
    groups = dict(transfer=FIELD[:2], **{r: (r,) for r in FIELD})
    fits = dict(original=FITS[:1], repeat=FITS[1:], pooled=FITS)
    return {name: {group: _panel(keys, draws, games, origins, rivals) for group, rivals in groups.items()}
            for name, origins in fits.items()}
