"""E616. Verify two independent three-way frozen Scratch search panels.

Run from game/ as python -IB bench/neural/compact_search.py ROOT.
ROOT contains verified/ (E614 fitted models) and search/{a,b}/{base,legal,learned}.
"""
import argparse
from collections import Counter
from itertools import combinations
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import difference, matched_panels
from dual_report import digest, require
from queue_span import PARENTS, PAST_SHA
from scorecard import FINAL, SIDES, TRANSFER, paired, read_rows
from search_curve import ARMS, arm

REFERENCE = 'f927cc86caf8ca8e13ebd309c19e091427818703d081fac615a9926bbdc33e86'
SCORES = '920672daf1f540620da4a0628a6ba78bd8465f5384140c2078e43ed4c31b4820'
ORDER = {'a': ('legal', 'base', 'learned'), 'b': ('learned', 'base', 'legal')}


def settings(parent, label, sampler):
    require(label in ARMS, 'Unknown search arm')
    search = None if label == 'base' else dict(count=2, proposals=8, limit=6,
                                               generator=sampler if label == 'learned' else None)
    return dict(reference=REFERENCE, checkpoint=PARENTS['span-'+parent], past=PAST_SHA,
                games=48, start=0, version=2, pool='dev', deals='scratch-belief-e616-'+parent, seed=17,
                search=0, refinement=search, profiles={'net': 'manual-compact-9-pass'},
                sample=True, temperature=.6, max_steps=6000, manual=True, routes=False, selective=False,
                headless=True, runtime='bun', binary=False, deterministic=True, split_controls=True,
                parallel=96, workers=4, groups=1)


def read_arm(folder, parent, label, sampler):
    result = arm(folder, label)
    config = dict(result['settings'])
    controls = config.pop('controls')
    require(config == settings(parent, label, sampler) and set(controls) == set(FINAL)
            and result['compute']['games'] == 384 and result['compute']['seconds']
            and (label == 'base' or result['compute']['searched'] > 0), 'Wrong panel or empty search')
    hits = 0
    for opp in FINAL:
        cache, = (r for r in read_rows([folder/(opp+'.log')]) if 'control_cache_hits' in r)
        count = 48 if opp == 'hard' else 96
        require(cache == dict(control_cache_hits=0 if ORDER[parent][0] == label else count,
                              control_games=count, challenger_games=96, control_reference=controls[opp]),
                'Missing controls or unexpected cache reuse')
        hits += cache['control_cache_hits']
    return dict(result, cache_hits=hits)


def report(root):
    scores = (root/'verified/scores.json').read_bytes()
    require(digest(scores) == SCORES, 'Wrong E614 score report')
    pins = json.loads(scores)['models']
    by_parent = {}
    combined = {label: [] for label in ARMS}
    references = set()
    for parent in ORDER:
        folder = root/'search'/parent
        require(digest((root/'verified'/(parent+'.json')).read_bytes()) == pins[parent],
                'Changed learned assignment model')
        by_parent[parent] = {label: read_arm(folder/label, parent, label, pins[parent]) for label in ARMS}
        references.update(by_parent[parent]['base']['settings']['controls'].values())
        for name in ('legal', 'learned'):
            treatment, _, _, new, base = matched_panels(folder/name, folder/'base')
            require(treatment == 'refinement' and not any(d.capped for d in (*new, *base)),
                    'Unmatched comparison or unfinished games')
            combined[name].extend(new)
            if name == 'legal':
                combined['base'].extend(base)
    require(len(references) == 8, 'Expected fresh controls for each parent')
    rows = []
    for side in SIDES:
        for group in (*FINAL, 'transfer'):
            rivals = TRANSFER if group == 'transfer' else (group,)
            stats = {label: paired(deals, side, rivals) for label, deals in combined.items()}
            require(stats['base']['family_pairs'] == 48, 'Unexpected family coverage')
            contrasts = {new+'-'+old: difference(combined[new], combined[old], side, rivals)
                         for old, new in combinations(ARMS, 2)}
            rows.append(dict(seat=side, group=group, games=stats['base']['games'],
                             hard_control=stats['base']['hard_wins'],
                             wins={label: s['wins'] for label, s in stats.items()}, paired=contrasts))
    cost = {}
    for label in ARMS:
        total = Counter()
        seconds = {}
        for result in by_parent.values():
            compute = result[label]['compute']
            total.update({key: compute[key] for key in ('games', 'steps', 'searched', 'changed', 'rejected',
                                                         'pairs', 'windows', 'proposals', 'seconds')})
            total['cache_hits'] += result[label]['cache_hits']
            for opp, t in compute['seconds_by_opponent'].items():
                seconds[opp] = seconds.get(opp, 0.) + t
        cost[label] = dict(total, seconds_by_opponent=seconds)
    return dict(by_parent=by_parent, rows=rows, cost=cost,
                note='Each parent has its own draws on the same 48 development family pairs. '
                     'Paired differences cluster opponents within a deal. CPU timings sum challenger '
                     'arenas including overlap across parents. Control generation and fitting excluded.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.root), allow_nan=False))
