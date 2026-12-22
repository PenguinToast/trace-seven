"""E1283. Does search change the right clicks, conditional on how often it switches?

Re-use E1206 and E1249 ordinary games. Integrate over all permutations
of the switch labels within each group, retaining eligible root counts.
"""
from argparse import ArgumentParser
from collections import defaultdict
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
from span_window import _bind
from turn_credit_study import estimate
from turn_horizon import FIELD, HORIZONS
from turn_repeat_score import panel
from turn_returns import RECEIPTS
import turn_stakes_score as stakes


STAKES = {
    ('a', 'early'): '0bf8193d7dbdb9a39045c953bcc73502b479791e40c9ad4669206c0ba0e56d47',
    ('a', 'close'): 'd089d0ac676659ebedbba257571517e609b61a789dbfd0b42f98c0e21d90353f',
    ('b', 'early'): 'c091bc5375da66ab9b04894ac0464101223993b61d7a4028bf401b598f9d23a0',
    ('b', 'close'): '7ec3b5558dd6cf00b2d03c2142f7fe64c8091f15d478df4d3a436fa07a4c7018',
}
N = 144


def observations(row, actual, choices):
    root = row['root']
    if not root:
        return None
    a, b = root['moves']
    pa, pb = root['probs']
    require(0 < pa <= 1 and 0 <= pb <= 1 and pa+pb < 1.00001 and root['greedy'] in (a, b)
            and all(choices[h] in (a, b) for h in HORIZONS), 'Invalid candidate distribution')
    # Condition on whether the proposed change favors the more probable move
    # and whether that move has at least three times the other's probability.
    group = (root['greedy'] == a, max(pa, pb) >= 3*min(pa, pb))
    switches = [int(choices[h] == b) for h in HORIZONS]
    require(len(actual) == 3 and all(set(pair) == {str(a), str(b)} for pair in actual), 'Missing future')
    delta = sum(int(pair[str(b)]['winner'] == 'runner')-int(pair[str(a)]['winner'] == 'runner')
                for pair in actual)
    return group, switches, delta


def data(directory):
    def recent(row, later):
        return observations(row, [row['actual'], *later], row['choices'])

    read = _bind(stakes.read, effects=recent)
    rows, source = {}, None
    for grid in 'ab':
        old, receipts, _ = panel(directory, grid, 3)
        require(tuple(receipts) == RECEIPTS[grid], 'Different E1206 draws')
        for ref, choices, actual in old:
            k = ('sustain', grid, ref['corp'], ref['index'])
            require(k not in rows, 'Repeated Sustain opening')
            rows[k] = observations(ref, actual, choices)
        for arm in stakes.ARMS_BY_TIME:
            table, proof = read(directory, grid, arm, STAKES[grid, arm])
            require(source is None or source == proof, 'Mixed E1249 comparisons')
            source = proof
            for (i, foe), item in table.items():
                rows[arm, grid, foe, i] = item
    require(set(rows) == {(t,g,f,i) for t in ('sustain','early','close')
                          for g in 'ab' for f in FIELD for i in range(N)}, 'Missing comparison')
    return rows


def adjusted(group):
    """Return net wins minus a random permutation, full and omitting each registration."""
    # group contains at most one root per physical registration.
    columns = np.asarray([[1, *switch, delta, *(delta*s for s in switch)] for _, switch, delta in group])
    indices = [i for i, _, _ in group]
    require(len(set(indices)) == len(indices) > 0, 'Unexpected cluster reuse')
    totals = np.tile(columns.sum(0), (N+1, 1))
    totals[1+np.asarray(indices)] -= columns
    n, count, delta, gains = totals[:, :1], totals[:, 1:4], totals[:, 4:5], totals[:, 5:]
    control = count*delta/np.maximum(n, 1)
    return gains-control, count[0], gains[0], int(delta[0, 0])


def analyze(rows):
    full = defaultdict(list)
    coarse = defaultdict(list)
    n = len(rows)
    require(n and n % N == 0, 'Missing outcomes')
    for (period, grid, foe, i), record in rows.items():
        if record is not None:
            group, switches, delta = record
            item = (i, switches, delta)
            full[period, grid, foe, *group].append(item)
            coarse[period, grid, foe].append(item)

    # Recompute switch rates after *jointly* removing all observations of
    # each of the 144 registrations. Include untriggered games as zeros.
    den = 3*np.r_[n, np.full(N, n-n//N)]
    gaps = []
    for groups in (full, coarse):
        gap, counts, gains, deltas = zip(*(adjusted(g) for g in groups.values()), strict=True)
        gaps.append(np.sum(gap, axis=0)*100)
    result = dict(games=n, roots=sum(map(len, full.values())), groups=len(full),
                  singleton_groups=sum(len(g)==1 for g in full.values()), horizons={})
    for j, h in enumerate(HORIZONS):
        gain = int(sum(row[j] for row in gains))
        result['horizons'][h] = dict(switches=int(sum(row[j] for row in counts)), net_wins=gain,
            vs_sample_pp=100*gain/den[0], vs_coin_pp=100*(gain-.5*sum(deltas))/den[0],
            vs_matched_pp=estimate(gaps[0][:, j], den), vs_coarse_pp=estimate(gaps[1][:, j], den))
    result['turn_minus_next_matched_pp'] = estimate(gaps[0][:, 1]-gaps[0][:, 0], den)
    result['two_minus_next_matched_pp'] = estimate(gaps[0][:, 2]-gaps[0][:, 0], den)
    return result


def report(directory):
    rows = data(directory)
    keep = {'all': rows}
    for period in ('sustain', 'early', 'close'):
        keep[period] = {k: v for k,v in rows.items() if k[0] == period}
    for label, foes in [('transfer', FIELD[:2]), *((f, (f,)) for f in FIELD)]:
        keep[label] = {k: v for k,v in rows.items() if k[2] in foes}
    return {label: analyze(selected) for label, selected in keep.items()}


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    print(json.dumps(report(cli.parse_args().directory), sort_keys=True, allow_nan=False))
