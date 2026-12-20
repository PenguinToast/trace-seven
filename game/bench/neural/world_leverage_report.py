"""E621. Contrast the same move pair across complete common world pools.

The target is conditional sensitivity of the frozen critic, not win probability.
Compute the exact probability of switching over all ordered pairs plus the
single paired realization of E616's decision rule. Never interpret a marginal
probability difference as the count of different moves under common randomness.
"""
import argparse
from collections import defaultdict
import json
from math import sqrt
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _resolve
from dual_report import digest, require
from pair_belief import pairs
import world_leverage as capture


CAPTURES = {
    'a': 'b58b213ddb692892710b2055232cc81778c8bc89b1ec58502cbd1fb4513a82e4',
    'b': 'cd09c9d3c22d5e9eaa3be8b8920ca550de4252bfdc1338349e997601ae23178b',
}


def measure(row):
    """Measure a single eligible root. Reject incomplete pools from the main comparison."""
    outcomes = row.get('pairs', ())
    if len(outcomes) != 8 or None in outcomes:
        return None
    weights = torch.tensor(row['weights'], dtype=torch.float64)
    scores = np.asarray(outcomes, dtype=np.float64)
    require(weights.shape == (8,) and torch.isfinite(weights).all() and scores.shape == (8, 2)
            and (np.abs(scores) <= 1).all(), 'Invalid assignment or value')
    delta = scores[:, 1] - scores[:, 0]
    low, high = delta.min(), delta.max()
    # The unordered draw probabilities are all that matters for a symmetric rule.
    dist = pairs(weights).numpy()
    i, j = np.triu_indices(8, k=1)
    prob = dist[i, j] + dist[j, i]
    require(abs(prob.sum()-1.) < 1e-10, 'Lost probability mass')
    decisions = np.array([_resolve(dict(moves=[0, 1], outcomes=[outcomes[u], outcomes[v]]), iter(()))
                          for u, v in zip(i, j)])
    draws = {}
    for arm in ('legal', 'learned'):
        u, v = sorted(row[arm])
        require(0 <= u < v < 8, 'Expected two different proposals')
        draws[arm] = np.flatnonzero((i == u) & (j == v)).item()
    # Factor the two gates on the already scored common candidates. A change in
    # sensitivity under a different rule does not estimate its playing strength.
    positive = np.minimum(delta[i], delta[j]) > 0
    mean = (delta[i]+delta[j])/2
    require(np.array_equal(decisions, positive & (mean > .08)), 'Arena switch rule changed')
    result = dict(span=float(high-low), reversal=int(low < -1e-5 and high > 1e-5),
                  strong=int(low < -.04 and high > .04), flat=int(high-low <= 1e-5),
                  pair_tv=float(.5*np.abs(prob-1./28).sum()),
                  changed_pair=int(draws['legal'] != draws['learned']))
    for prefix, change in [('', decisions), ('both_positive_', positive),
                           ('margin_', mean > .08), ('mean_', mean > 0)]:
        uniform = change.mean()
        weighted = change @ prob
        selected = {k: int(change[idx]) for k, idx in draws.items()}
        effects = dict(variable=int(0 < uniform < 1), legal_p=float(uniform), learned_p=float(weighted),
                       action_tv=float(abs(weighted-uniform)),
                       changed_action=int(selected['legal'] != selected['learned']), **selected)
        result.update({prefix+k: v for k, v in effects.items()})
    return result


def summary(records):
    complete = [(game, result) for game, result in records if result is not None]
    totals = dict(attempts=len(records), complete=len(complete), games=len({g for g, _ in complete}))
    if not complete:
        return totals
    observations = [result for _, result in complete]
    for key in observations[0]:
        values = [r[key] for r in observations]
        totals[key] = sum(values) if type(values[0]) is int else float(np.mean(values))
    # A longer game contributes more roots. Keep those roots together in
    # uncertainty estimates for the mean probability shift on this schedule.
    sums = defaultdict(float)
    for game, result in complete:
        sums[game] += result['action_tv'] - totals['action_tv']
    n = len(sums)
    if n > 1 and any(sums.values()):
        radius = 1.96*sqrt(n/(n-1)*sum(v*v for v in sums.values()))/len(complete)
        totals['action_tv95'] = [max(0., totals['action_tv']-radius), min(1., totals['action_tv']+radius)]
    return totals


def report(folder):
    groups = defaultdict(list)
    hashes = {}
    for arm in 'ab':
        raw = (folder/f'{arm}.json').read_bytes()
        hashes[arm] = digest(raw)
        require(hashes[arm] == CAPTURES[arm], 'Incomplete or changed branch capture')
        data = json.loads(raw)
        _, ordinary = capture.opening_tapes.load(arm, 1)
        expected = sorted(sorted(ordinary, key=lambda i: digest(f'e621/{arm}/{i}'.encode()))[:144])
        require(capture.pins(arm).items() <= data.items()
                and capture.opening_tapes.MARKERS[arm, 1] == data['tape']['marker']
                and data['games'] == expected, 'Wrong tape, parent or sample')
        windows = defaultdict(int)
        for row in data['rows']:
            deal, side, w = row['deal'], row['side'], row['window']
            windows[deal, side] += 1
            require(side in ('runner', 'corp') and deal in data['games'] and windows[deal, side] == w,
                    'Wrong game or missing decision')
            phase = 'first6' if w <= 6 else 'later'
            entry = ((arm, deal), measure(row))
            groups['all'].append(entry)
            for parent in (arm, 'both'):
                root = f'{parent}/{side}/{phase}'
                groups[root].append(entry)
                for segment in ['action-'+row['kind'], *row['zones']]:
                    groups[root+'/'+segment].append(entry)
    return dict(hashes=hashes, groups={k: summary(v) for k, v in sorted(groups.items())})


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folder', type=Path)
    torch.set_num_threads(1)
    print(json.dumps(report(p.parse_args().folder), allow_nan=False))
