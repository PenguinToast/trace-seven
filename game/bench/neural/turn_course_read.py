"""E1282. Verify the entire series and compare published whole-game planning outcomes.

Run from operator game/. Supply the result.json digests by first offset
(0, 16, 32, 48), A then B for each. --pilot reads only the first pair.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import turn_course as game
from turn_course_score import ARMS, FIELD, reliability, summarize, weights
from turn_replan import audit


WORK = ((0,), (16, 64, 112), (32, 80, 128), (48, 96))
HORIZONS = (('next', 'turn'), ('turn', 'two'), ('next', 'two'))


def read(path, pin):
    raw = regular(path).read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed planning evidence')
    return json.loads(raw)


def same_paths(left, right):
    # A complete earlier landmark must be reproducible on deeper simulations
    # started from this very same proposal, evidence and random streams.
    require(left['moves'] == right['moves'] and left['prefix'] == right['prefix'], 'Different proposals')
    require(left['paths'] == right['paths'], 'Different shared synthetic paths')


def compare(rows, short, long):
    counts = Counter()
    for row in rows:
        a, b = row[short], row[long]
        j = audit(a, b)
        stop = j+1 if j is not None else len(a['roots'])
        for x, y in zip(a['roots'][:stop], b['roots'][:stop], strict=True):
            earlier = y['earlier'][short]
            counts['paired'] += 1
            # A deeper branch can stop before an unavailable earlier
            # landmark (e.g. when the next main menu has a single option).
            if x['paths'] == earlier:
                counts['identical'] += 1
            elif any(None in v for v in earlier) or any(None in v for v in x['paths']):
                counts['missing'] += 1
                for u, v in zip(x['paths'], earlier, strict=True):
                    require(all(l is None or r is None or l == r for l, r in zip(u, v, strict=True)),
                            'Changed observed synthetic path')
            else:
                same_paths(x, dict(y, paths=earlier))
        if j is None:
            continue
        counts['changed_games'] += 1
        counts['first_root' if j == 0 else 'later_root'] += 1
        counts['win_changes'] += (a['winner'] == 'runner') != (b['winner'] == 'runner')
        counts['net'] += int(b['winner'] == 'runner')-int(a['winner'] == 'runner')
    return dict(counts)


def load(directory, pins, *, pilot=False):
    work = WORK[:1] if pilot else WORK
    jobs = [(g, offsets) for offsets in work for g in 'ab']
    require(len(set(pins)) == len(pins) == len(jobs) and game.ARMS == ARMS and game.FIELD == FIELD,
            'Wrong job or result set')
    if not pilot:
        import turn_robust
        from turn_course_score import schedule
        require([v[0] for v in turn_robust.families()] ==
                [tuple(k.rsplit('-', 1)[0] for k in schedule(i)) for i in range(144)], 'Changed family order')
    system = {g: game.evidence(g, shutil.which('bun')) for g in 'ab'}
    require(all(v['reference'] == game.REFEREE for v in system.values()), 'Changed game engine')
    rows, timings = [], {}
    for (grid, offsets), pin in zip(jobs, pins, strict=True):
        root = directory/f'turn-course-e1282-{grid}-{offsets[0]}'
        result = read(root/'result.json', pin)
        require(result['evidence'] == system[grid] and set(result['files']) == {f'{i}.json' for i in offsets},
                'Wrong code, weights or batches')
        for offset in offsets:
            name = f'{offset}.json'
            batch = read(root/name, result['files'][name])
            require(batch['schedule'] == game.config(grid, offset) and 0 < batch['elapsed'] < 86400,
                    'Changed CPU comparison')
            timings[grid+'-'+str(offset)] = batch['elapsed']
            matches = batch['schedule']['jobs'][::len(ARMS)]
            for row, job in zip(batch['rows'], matches, strict=True):
                require((row['grid'], row['index'], row['corp']) == (grid, job['index'], job['corp']),
                        'Reordered development game')
                game.check(row)
                rows.append(row)
    rows.sort(key=lambda r: (r['index'], r['grid'], FIELD.index(r['corp'])))
    return rows, timings


def report(directory, pins, *, pilot=False):
    rows, timing = load(directory, pins, pilot=pilot)
    return score(rows, timing, pins, pilot)


def score(rows, timing, pins, pilot):
    result = summarize(rows, n=game.BATCH if pilot else 144)
    result.update(pins=list(pins), elapsed=timing, pilot=pilot, observations={}, shared={}, reliability={})
    cells, _ = weights(result['registrations'], result['draws'])
    for arm in ARMS:
        counts = Counter()
        for r in rows:
            counts.update(r[arm]['counts'])
        result['observations'][arm] = dict(counts)
    for short, long in HORIZONS:
        name = long+'_minus_'+short
        counts = compare(rows, short, long)
        require(counts.get('net', 0) == result['panels']['all']['contrasts'][name]['net'],
                'Unexplained change in results')
        result['shared'][name] = counts
        result['reliability'][name] = reliability(rows, cells, short, long)
    return result


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('pins', nargs='+')
    cli.add_argument('--pilot', action='store_true')
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
