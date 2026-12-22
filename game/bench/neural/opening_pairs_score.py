"""Compare opening action values trained with matched future policy draws.

Run opening_pairs_score.py .neural SHA_A0 SHA_A1 SHA_B0 SHA_B1 with one
BLAS thread. Decisions are evaluated on reserved training registrations.
No development panels, hidden labels, or downstream model changes.
"""
from argparse import ArgumentParser
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import re
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from opening_pairs import LABEL, REFERENCE, proposal, target
import draw_slope as source
from native_audit import _verify


COLLECTOR = '3dd7a9300fd8f86e525bf947c7060ab6fa8ed4541fcf64b8559d734cf1f03a84'
MODEL = '60f628a2c4d560bf8e889cc70c0f9ad451c465c2034b1394d9418f2f002457fb'
N = 430
NAMES = ('one', 'two', 'terminal')
FILES = {'roots.json', 'features.npy', 'work.json'} | {
    f'{stem}-{arm}.json' for stem in ('arm', 'audit') for arm in range(2)}


def checked(path, pin):
    raw = regular(path).read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed publication')
    return raw


def verify_arm(arm, audit):
    ends, digests, trace = (arm[k] for k in ('ends', 'digests', 'trace'))
    require(len(audit) == len(ends) == len(digests) == len(trace) == N, 'Incomplete independent audit')
    for i, (end, digest, path, result) in enumerate(zip(ends, digests, trace, audit, strict=True)):
        require(end['i'] == i and end['winner'] in ('corp', 'runner') and
                end['steps'] == len(path)+end['forced_passes'] and re.fullmatch('[a-f0-9]{64}', digest),
                'Incomplete terminal trace')
        _verify(i, result, end, digest)


def observed(root, index, slot, arms):
    paths = [a['trace'][index] for a in arms]
    wins = [int(a['ends'][index]['winner'] == 'runner') for a in arms]
    if root is None:
        require(paths[0] == paths[1] and arms[0]['ends'][index] == arms[1]['ends'][index]
                and arms[0]['digests'][index] == arms[1]['digests'][index], 'Different untriggered games')
        return wins, None
    t = root['tick']
    logits = np.asarray(root['scores'])
    actions, broad = proposal(logits, f'{LABEL}/menu/{slot}/{index}')
    require(root['actions'] == actions and root['broad'] is broad and 0 <= t < min(map(len, paths))
            and root['turn'] >= target(slot, index) and paths[0][:t] == paths[1][:t]
            and [p[t] for p in paths] == actions and re.fullmatch('[a-f0-9]{64}', root['digest']),
            'Changed opening action or history')
    labels = []
    for win, values in zip(wins, root['future'], strict=True):
        require(len(values) <= 2 and all(-1 <= v <= 1 for v in values), 'Invalid continuation')
        labels.append([(v+1)/2 for v in values] + [win]*(3-len(values)))
    return wins, np.subtract(*labels)


def sample(folder, slot, pin):
    path = folder/f'opening-pairs-e1238-{slot}-{N}'
    record = json.loads(checked(path/'proof.json', pin))
    original = record['original']
    require(record['study'] == LABEL and record['slot'] == slot and record['games'] == N
            and record['registration'] == source.PAIRS and record['actor'] == source.ACTOR
            and record['model'] == MODEL and record['code'] == COLLECTOR and record['reference'] == REFERENCE
            and original['parent'] == source.PARENTS[slot] and original['marker'] == source.MARKERS[slot]
            and set(record['files']) == FILES, 'Unrecognized experiment')

    def fetch(file):
        return checked(path/file, record['files'][file])

    spec = json.loads(fetch('work.json'))
    require(spec['games'] == spec['parallel'] == N and spec['seed'] == original['deal']
            and sha256(json.dumps(spec['pairs'], sort_keys=True).encode()).hexdigest() == source.PAIRS,
            'Incorrect registration order')
    identities = [json.dumps([(d['identity'], d['cards']) for d in pair], sort_keys=True) for pair in spec['pairs']]
    require(len(set(identities)) == len(identities) == N, 'Repeated training match')
    roots = json.loads(fetch('roots.json'))
    z = np.load(BytesIO(fetch('features.npy')), allow_pickle=False)
    arms = [json.loads(fetch(f'arm-{i}.json')) for i in range(2)]
    for i, arm in enumerate(arms):
        verify_arm(arm, json.loads(fetch(f'audit-{i}.json')))
    require(len(roots) == N and z.ndim == 2 and z.shape[1] == 192 and np.isfinite(z).all(), 'Invalid features')
    offset = 0
    rows = []
    for i, root in enumerate(roots):
        wins, y = observed(root, i, slot, arms)
        if root is None:
            rows.append((i, slot, wins, False, False, 0., np.zeros(192), np.zeros(3)))
            continue
        a, b = root['actions']
        scores = root['scores']
        gap = z[offset+a].astype(float)-z[offset+b].astype(float)
        rows.append((i, slot, wins, True, root['broad'], scores[a]-scores[b], gap, y))
        offset += len(scores)
    require(offset == len(z), 'Misaligned action features')
    return rows


def fit(x, y, test):
    """Shared linear action head. Reverse the pair and the predicted gap negates.

    Scale-invariant ridge. The trace of the hat matrix is at most sixteen.
    No intercept, search over penalties or use of held outcomes.
    """
    gram = x.T@x
    penalty = np.trace(gram)/16
    require(penalty > 0 and np.isfinite(penalty), 'Degenerate training contrast')
    return test@np.linalg.solve(gram+penalty*np.eye(len(gram)), x.T@y)


def decision_effect(wins, prediction, active):
    require(wins.shape == (len(active), 2) and prediction.shape == active.shape and
            np.isfinite(prediction).all() and np.isin(wins, [0, 1]).all(), 'Invalid decision panel')
    choose = active & (prediction < 0)
    return choose, choose*(wins[:, 1]-wins[:, 0])


def summary(rows):
    index, slot, wins, active, broad, margin, x, y = map(np.asarray, zip(*rows, strict=True))
    held = index % 3 == 0
    train = ~held & active
    require(held.sum() == 576 and len(rows) == 1720 and
            all(np.array_equal(index[slot == i], np.arange(N)) for i in range(4)),
            'Incomplete registration split')
    q = fit(x[train], y[train], x[held])
    observed_wins = wins[held]
    expected = observed_wins[:, 0]
    ids, groups = np.unique(index[held], return_inverse=True)
    require(len(ids) == 144 and (np.bincount(groups) == 4).all(), 'Missing siblings')
    draws = np.random.default_rng(1238).multinomial(144, np.full(144, 1/144), size=10000)

    def stats(change):
        total = np.bincount(groups, weights=change)
        sims = 100*(draws@total)/len(change)
        return dict(pp=float(100*change.mean()), paired95_pp=np.quantile(sims, [.025, .975]).tolist(),
                    net=int(change.sum()), learner=[int(change[slot[held] == i].sum()) for i in range(4)])

    results, changes = {}, {}
    for j, name in enumerate(NAMES):
        choice, delta = decision_effect(observed_wins, q[:, j], active[held])
        changes[name] = delta
        results[name] = dict(changed=int(choice.sum()), gains=int((delta > 0).sum()),
                             losses=int((delta < 0).sum()), wins=int(expected.sum()+delta.sum()),
                             **stats(delta))
    def subset(mask):
        use = mask & active[held]
        diff = expected-observed_wins[:, 1]
        return dict(eligible=int(use.sum()), favorite=int(expected[use].sum()),
                    alternative=int(observed_wins[use, 1].sum()), flips=int(np.count_nonzero(diff[use])),
                    contribution=stats(np.where(use, diff, 0)))

    # Present the original policy's advantage over trying the alternative,
    # and record how often a different click actually changed a winner.
    return dict(fit=int(train.sum()), held=len(expected), eligible=int(active[held].sum()),
                favorite=int(expected.sum()), alternative=int(observed_wins[:, 1].sum()),
                flips=int((observed_wins[:, 0] != observed_wins[:, 1]).sum()),
                preference=stats(expected-observed_wins[:, 1]), heads=results,
                two_minus_one=stats(changes['two']-changes['one']),
                two_minus_terminal=stats(changes['two']-changes['terminal']),
                runner_up=subset(~broad[held]), uniform_other=subset(broad[held]))


def report(folder, pins):
    require(len(set(pins)) == len(pins) == 4, 'Four independent publications required')
    rows = [row for slot, pin in enumerate(pins) for row in sample(folder, slot, pin)]
    return dict(pins=list(pins), **summary(rows))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('pins', nargs=4)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
