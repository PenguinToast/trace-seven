"""E1284. Authenticate E1282 and replay pins before accepting the exact panel.

From operator game/ supply the original pins in E1282 order then the
replay pins in that same order. Use --pilot for the first two of each.
"""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import turn_course_read as course
import turn_exact as replay


def key(row):
    return row['grid'], row['index'], row['corp']


def flagged(rows):
    affected = {}
    stats = Counter()
    for row in rows:
        delta = replay.discrepancies(row)
        stats['max_abs'] = max(stats['max_abs'], delta.pop('maximum'))
        stats.update(delta)
        if any(delta.values()):
            affected[key(row)] = row
            stats['probability_groups'] += delta['probabilities'] > 0
            stats['forecast_groups'] += delta['forecasts'] > 0
    stats['affected'] = len(affected)
    stats['unaffected'] = len(rows)-len(affected)
    return affected, stats


def verify_batch(rows, replacements):
    require([key(row) for row in rows] == [key(row) for row in replacements], 'Wrong replay cohort')
    changes = []
    for row, new in zip(rows, replacements, strict=True):
        change = replay.reconcile(row, new)
        if change:
            changes.append(dict(game=list(key(row)), first=change))
    return changes


def report(directory, pins, *, pilot=False):
    return assemble(directory, pins, pilot=pilot)


def assemble(directory, pins, *, pilot=False, reviewed=None):
    """The E1285 reader also accounts for explicitly pinned interrupted jobs."""
    jobs = [(g, batch) for batch in (course.WORK[:1] if pilot else course.WORK) for g in 'ab']
    n = len(jobs)
    require(len(set(pins)) == len(pins) == 2*n, 'Wrong number of pins')
    rows, elapsed = course.load(directory, pins[:n], pilot=pilot)
    targets, audit = flagged(rows)
    proof = dict(pins=pins[n:], seconds={}, changes=[], discrepancies=dict(audit),
                 original_wins={a: sum(r[a]['winner'] == 'runner' for r in rows) for a in course.ARMS},
                 rows=0, unique=0)
    evidence = {g: replay.evidence(g, shutil.which('bun')) for g in 'ab'}
    fixed = {}
    for (grid, offsets), pin, source in zip(jobs, pins[n:], pins[:n], strict=True):
        tag = (grid, offsets[0])
        if reviewed and tag in reviewed:
            batches = reviewed[tag](directory, offsets, pin, source, evidence[grid], rows)
            require(set(batches) == set(offsets), 'Incomplete reviewed job')
            manifest = None
        else:
            root = directory/f'turn-exact-e1284-{grid}-{offsets[0]}'
            manifest = course.read(root/'result.json', pin)
            require(manifest['pin'] == source and manifest['evidence'] == evidence[grid] and
                    set(manifest['files']) == {f'{i}.json' for i in offsets}, 'Wrong repair inputs')
            batches = {k: course.read(root/f'{k}.json', manifest['files'][f'{k}.json']) for k in offsets}
        total = 0
        for offset, batch in batches.items():
            require(0 <= batch['elapsed'] < 86400, 'Bad elapsed time')
            proof['seconds'][grid+'-'+str(offset)] = batch['elapsed']
            expected = [r for (g, i, _), r in targets.items() if g == grid and
                        offset <= i < offset+course.game.BATCH]
            proof['changes'].extend(verify_batch(expected, batch['rows']))
            for row in batch['rows']:
                require(key(row) not in fixed, 'Repeated replay')
                fixed[key(row)] = row
                total += sum(row[a]['counts'].get(k, 0) for a in course.ARMS for k in ('live','sample'))
        if manifest is None:
            proof.setdefault('reviewed_rows', {})[grid+'-'+str(offsets[0])] = total
            continue
        require(total == manifest['seen'] and int(total > 0) <= manifest['unique'] <= total,
                'Unaccounted replay inputs')
        proof['rows'] += total
        proof['unique'] += manifest['unique']
    require(fixed.keys() == targets.keys(), 'Incomplete numerical replay')
    exact = [fixed.get(key(r), r) for r in rows]
    require(not flagged(exact)[0], 'Residual numerical mismatch')
    result = course.score(exact, elapsed, pins[:n], pilot)
    result['replay'] = proof
    return result


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('pins', nargs='+')
    cli.add_argument('--pilot', action='store_true')
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
