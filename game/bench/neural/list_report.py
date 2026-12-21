"""Summarize E1050. Run list_report.py CAPTURE SHA256 on the operator CPU."""
import argparse
from collections import defaultdict
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import list_fit as fit
from list_gradient import ORDINARY, sources


def read(path, pin):
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Different list study')
    with np.load(BytesIO(raw), allow_pickle=False) as data:
        require(tuple(data['names']) == fit.NAMES and int(data['shuffles']) == fit.SHUFFLES and
                float(data['kl']) == fit.TARGET, 'Wrong comparison')
        records, pairs = (json.loads(str(data[k])) for k in ('records', 'pairs'))
        scores = data['scores']
    require([(r['job'], r['lane']) for r in records] ==
            [(j, l) for j in ('cache-a', 'cache-b') for l in ('lane0', 'lane1')]
            and len({r['parent'] for r in records}) == len({r['marker'] for r in records}) == 4
            and all(r['games'] == ORDINARY == len(pairs) for r in records), 'Incomplete cohort')
    require(scores.shape == (4, ORDINARY, len(fit.NAMES), 4) and np.isfinite(scores).all()
            and (scores[..., 0] == scores[:, :, :1, 0]).all()
            and (scores[..., 1] >= 0).all(), 'Bad totals')
    folds, _ = fit.assignments(pairs)
    eligible = np.zeros(ORDINARY, dtype=bool)
    eligible[folds[0]+folds[1]] = True
    require((scores[:, eligible, :, 0] > 0).all() and (scores[:, ~eligible] == 0).all()
            and all(sum(s[:, 0, 0]) <= r['decisions'] <= r['rows']
                    for s, r in zip(scores, records, strict=True)), 'Mismatched fold totals')
    return records, pairs, scores


def clusters(pairs):
    # Link on either exact list, including transitive repeats through
    # ineligible pairs. Resample all four learners together.
    links = defaultdict(list)
    for i, pair in enumerate(pairs):
        for d in pair:
            links[d['side'], d['identity'], tuple(sorted(d['cards'].items()))].append(i)
    ids = np.arange(len(pairs))
    for indices in links.values():
        ids[np.isin(ids, ids[indices])] = ids[indices[0]]
    return [np.flatnonzero(ids == key) for key in np.unique(ids)]


def averages(totals):
    # Per million voluntary decisions, including mean KL in millionths.
    return 1e6 * totals[..., 1:] / totals[..., :1]


def coverage(pairs, scores):
    """Show where a shuffled validation vector had little freedom to vary."""
    folds, donors = fit.assignments(pairs)
    distinct, possible, missing = [], [], []
    for training, testing in (folds, folds[::-1]):
        fitted_ids = {pairs[i][0]['identity'] for i in training}
        for i in testing:
            corp = pairs[i][0]
            if corp['identity'] not in fitted_ids:
                missing.append(i)
            options = {tuple(sorted(pairs[j][0]['cards'].items())) for j in testing
                       if fit.group(pairs[j][0]) == fit.group(corp) and pairs[j][0]['cards'] != corp['cards']}
            used = {tuple(sorted(pairs[j][0]['cards'].items())) for j in donors[:, i]}
            require(used and used <= options, 'Unmatched shuffled game')
            if len(used) > 1:
                distinct.append(i)
            if len(options) > 1:
                possible.append(i)
    subset = sorted(set(distinct)-set(missing))
    return dict(eligible=sum(map(len, folds)), multiple_possible=len(possible), multiple_used=len(distinct),
                no_fit_identity=len(missing), sensitivity_games=len(subset),
                sensitivity=averages(scores[:, subset].sum((0, 1))).tolist() if subset else None)


def summarize(pairs, scores, *, draws=4000):
    totals = scores.sum(0)
    groups = np.stack([totals[idx].sum(0) for idx in clusters(pairs)])
    groups = groups[groups[:, 0, 0] > 0]
    rng = np.random.default_rng(1050)
    weights = rng.multinomial(len(groups), np.full(len(groups), 1/len(groups)), size=draws)
    boot = averages(np.einsum('ig,gkm->ikm', weights, groups))
    mean = averages(totals.sum(0))
    results = {}
    for i, key in enumerate(fit.NAMES):
        arm = dict(mean=mean[i].tolist(), learners=averages(scores[:, :, i].sum(1)).tolist())
        if i:
            diff = boot[:, 0]-boot[:, i]
            arm['list_minus_arm'] = (mean[0]-mean[i]).tolist()
            arm['interval'] = np.percentile(diff, [2.5, 97.5], axis=0).tolist()
        results[key] = arm
    folds, _ = fit.assignments(pairs)
    return dict(eligible=list(map(len, folds)), clusters=len(groups),
                decisions=int(totals[:, 0, 0].sum()), arms=results)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('path', type=Path)
    cli.add_argument('pin')
    cli.add_argument('--attempt', type=Path, help='Check immutable markers even after a snapshot rotates')
    args = cli.parse_args()
    records, pairs, scores = read(args.path, args.pin)
    if args.attempt:
        course, selected, current = sources(args.attempt.absolute())
        require(pairs == current, 'Different registrations')
        for record, (name, lane, _, marker, _, _, _) in zip(records, selected, strict=True):
            require((name, lane, marker, course.parents[name][lane]['checkpoint']) ==
                    tuple(record[k] for k in ('job', 'lane', 'marker', 'parent')), 'Different training evidence')
    print(json.dumps(dict(rows=sum(r['rows'] for r in records),
                          voluntary=sum(r['decisions'] for r in records),
                          coverage=coverage(pairs, scores), **summarize(pairs, scores))))
