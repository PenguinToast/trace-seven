"""E623 and E651. Compare the same siblings on common deals through update 240."""
import argparse
from collections import Counter
import json
from math import sqrt
from pathlib import Path
from statistics import mean, stdev
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import ControlCache, control_checksum, _lineup
from dual_report import digest, require
from span_cross import ENDPOINTS, MIDPOINTS, OPENINGS, PARENTS, PROFILE, REFERENCE, schedule, settings

TERMINALS = {
    'a': '3468aaac15a1a2039a1ce778c6951ace5fcc60b25ee43b45a098dc2081c6735f',
    'b': '181c02b81d6541a622086619779cedef40e33532695496018816c441cd28f7f6',
}


def interval(changes):
    estimate = mean(changes)
    radius = 1.96*stdev(changes)/sqrt(len(changes))
    return dict(delta=estimate, paired95=[max(-1., estimate-radius), min(1., estimate+radius)] if radius else None)


def contrasts(games):
    """Pair each sibling with the parent, then average within the opening."""
    require(len(games) > 1 and all(len(row) == 4 and set(row) <= {0, 1} for row in games),
            'Expected complete parent, child, child and control rows')
    return dict(openings=len(games), wins=list(map(sum, zip(*games))),
                average=interval([.5*(a+b)-base for base, a, b, _ in games]),
                first=interval([a-base for base, a, _, _ in games]),
                second=interval([b-base for base, _, b, _ in games]),
                vs_hard_control=interval([.5*(a+b)-control for _, a, b, control in games]))


def read(root, arm, opponent, source, inference, lineups, *, endpoint=None):
    ids = json.loads(source)['weights']
    enemy = ids['b' if arm == 'a' else 'a'] if opponent == 'past' else None
    jobs = schedule(opponent)
    config = settings(arm)
    cache = ControlCache(root/'cache', config, jobs, REFERENCE, 17, True, enemy, inference)
    result, control = {}, None
    panels = [(root, key, ids[key], source) for key in (arm, arm+'0', arm+'1')]
    if endpoint:
        end, proof = endpoint
        panels.extend((end, key, ENDPOINTS[key], proof) for key in (arm+'0', arm+'1'))
    for folder, key, policy, provenance in panels:
        data = json.loads((folder/f'{key}-{opponent}.json').read_bytes())
        require(data['pilot'] == policy and data['rival'] == (enemy or 'hard')
                and data['reference'] == REFERENCE and data['source'] == digest(provenance)
                and data['config'] == config and data['inference'] == inference
                and data['cache'] == cache.key and data['hits'] == (0 if key == arm else len(cache.controls)),
                'Unmatched candidate, simulator, opponent, control or settings')
        rows = data['results']
        checksum = control_checksum(cache.key, (dict(jobs[i], outcome=rows[i]) for i in cache.controls))
        if control is None:
            control = checksum
        require(data['control'] == control == checksum, 'Changed controls')
        label = key if folder == root else key+'-end'
        result[label] = {}
        for i, (job, row) in enumerate(zip(jobs, rows, strict=True)):
            j = job['index']
            require(row['i'] == i and row['winner'] in ('corp', 'runner')
                    and 0 < row['steps'] <= config['maxSteps'] and 'step_cap' not in row
                    and lineups.setdefault(j, _lineup(row, 'dev')) == _lineup(row, 'dev'),
                    'Mismatched deal or unfinished game')
            result[label][j, job['corp'], job['runner']] = row['winner']
    return result


def report(root, end=None):
    source = (root/'source.json').read_bytes()
    ids = json.loads(source)['weights']
    require(ids == {**MIDPOINTS, **{j[-1]: v for j, v in PARENTS.items()}}, 'Wrong checkpoint set')
    inference = json.loads((root/'a-hard.json').read_bytes())['inference']
    require(inference['profile'] == PROFILE and inference['threads'] == 1
            and inference['precision'] == 'highest' and inference['deterministic'] is True
            and inference['dtype'] == 'float32' and inference['temperature'] == 1.
            and inference['device'] == 'cpu', 'Unexpected inference')
    resolved, extended, endpoint = {}, {}, None
    if end:
        proof = (end/'source.json').read_bytes()
        final = json.loads(proof)
        require(end.resolve() != root.resolve() and final['weights'] == {**ids, **ENDPOINTS}
                and final['source'] == {k: dict(archive=sha, count=480) for k, sha in TERMINALS.items()},
                'Wrong endpoint checkpoint set')
        endpoint = (end, proof)
    for arm in 'ab':
        lineups = {}
        for opp in ('hard', 'past'):
            result = read(root, arm, opp, source, inference, lineups, endpoint=endpoint)
            for side in ('corp', 'runner'):
                def row(j):
                    def win(key, pilot):
                        pair = (pilot, opp) if side == 'corp' else (opp, pilot)
                        return int(result[key][j, *pair] == side)
                    baseline = [win(k, 'net') for k in (arm, arm+'0', arm+'1')] + [win(arm, 'hard')]
                    if end:
                        extended.setdefault((arm, opp, side), []).append(
                            (*baseline, win(arm+'0-end', 'net'), win(arm+'1-end', 'net')))
                    return baseline
                resolved[arm, opp, side] = [(row(j), tuple(x.rsplit('-',1)[0] for x in lineups[j][3]))
                                             for j in range(OPENINGS)]
    summary = []
    for opp in ('hard', 'past'):
        for side in ('corp', 'runner'):
            rows = {k: resolved[k, opp, side] for k in 'ab'}
            all_rows = rows['a'] + rows['b']
            counts = Counter(fam for _, fam in all_rows)
            require(len(counts) == OPENINGS and set(counts.values()) == {2}, 'Wrong roster')
            families = {}
            for pos, role in enumerate(('corp', 'runner')):
                families[role] = {family: contrasts([r for r, f in all_rows if f[pos] == family])
                                  for family in sorted({f[pos] for _, f in all_rows})}
            summary.append(dict(opponent=opp, seat=side, families=families,
                                by_parent={k: contrasts([r for r, _ in v]) for k, v in rows.items()},
                                **contrasts([r for r, _ in all_rows])))
    original = dict(inference=inference, weights=ids, rows=summary)
    if not end:
        return original
    require(digest(json.dumps(original, allow_nan=False).encode()) ==
            'b092568e2215f2f5b0e606c55639876ede312d7177772e6e94ec6093d9101416',
            'Changed E623 midpoint report')
    return dict(inference=inference, weights=final['weights'], source=final['source'],
                rows=[growth(extended, opp, side) for opp in ('hard', 'past') for side in ('corp', 'runner')])


def growth(extended, opp, side):
    from span_growth import paired
    grids = []
    by_seed = {}
    for arm in 'ab':
        rows = extended[arm, opp, side]
        require(len(rows) == OPENINGS, 'Incomplete parent grid')
        grids.append([(p, m+n, e+f, h) for p, m, n, h, e, f in rows])
        for i in (0, 1):
            single = [(r[0], r[1+i], r[4+i], r[3]) for r in rows]
            by_seed[arm+str(i)] = paired([single], 1, lanes=1)
    return dict(opponent='other_scratch' if opp == 'past' else 'hard', seat=side,
                by_seed=by_seed, **paired(grids, 1))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('--end', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.root, args.end), allow_nan=False))
