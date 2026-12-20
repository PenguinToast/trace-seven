"""E623. Recheck the six frozen policies and compare the siblings on common deals."""
from collections import Counter
import json
from math import sqrt
from pathlib import Path
from statistics import mean, stdev
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import ControlCache, control_checksum, _lineup
from dual_report import digest, require
from span_cross import MIDPOINTS, OPENINGS, PARENTS, PROFILE, REFERENCE, schedule, settings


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


def read(root, arm, opponent, source, inference, lineups):
    ids = json.loads(source)['weights']
    enemy = ids['b' if arm == 'a' else 'a'] if opponent == 'past' else None
    jobs = schedule(opponent)
    config = settings(arm)
    cache = ControlCache(root/'cache', config, jobs, REFERENCE, 17, True, enemy, inference)
    result, control = {}, None
    for key in (arm, arm+'0', arm+'1'):
        data = json.loads((root/f'{key}-{opponent}.json').read_bytes())
        require(data['pilot'] == ids[key] and data['rival'] == (enemy or 'hard')
                and data['reference'] == REFERENCE and data['source'] == digest(source)
                and data['config'] == config and data['inference'] == inference
                and data['cache'] == cache.key and data['hits'] == (0 if key == arm else len(cache.controls)),
                'Unmatched candidate, simulator, opponent, control or settings')
        rows = data['results']
        checksum = control_checksum(cache.key, (dict(jobs[i], outcome=rows[i]) for i in cache.controls))
        if control is None:
            control = checksum
        require(data['control'] == control == checksum, 'Changed controls')
        result[key] = {}
        for i, (job, row) in enumerate(zip(jobs, rows, strict=True)):
            j = job['index']
            require(row['i'] == i and row['winner'] in ('corp', 'runner')
                    and 0 < row['steps'] <= config['maxSteps'] and 'step_cap' not in row
                    and lineups.setdefault(j, _lineup(row, 'dev')) == _lineup(row, 'dev'),
                    'Mismatched deal or unfinished game')
            result[key][j, job['corp'], job['runner']] = row['winner']
    return result


def report(root):
    source = (root/'source.json').read_bytes()
    ids = json.loads(source)['weights']
    require(ids == {**MIDPOINTS, **{j[-1]: v for j, v in PARENTS.items()}}, 'Wrong checkpoint set')
    inference = json.loads((root/'a-hard.json').read_bytes())['inference']
    require(inference['profile'] == PROFILE and inference['threads'] == 1
            and inference['precision'] == 'highest' and inference['deterministic'] is True
            and inference['dtype'] == 'float32' and inference['temperature'] == 1.
            and inference['device'] == 'cpu', 'Unexpected inference')
    resolved = {}
    for arm in 'ab':
        lineups = {}
        for opp in ('hard', 'past'):
            result = read(root, arm, opp, source, inference, lineups)
            for side in ('corp', 'runner'):
                def row(j):
                    def win(key, pilot):
                        pair = (pilot, opp) if side == 'corp' else (opp, pilot)
                        return int(result[key][j, *pair] == side)
                    return [win(k, 'net') for k in (arm, arm+'0', arm+'1')] + [win(arm, 'hard')]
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
    return dict(inference=inference, weights=ids, rows=summary)


if __name__ == '__main__':
    print(json.dumps(report(Path(sys.argv[1])), allow_nan=False))
