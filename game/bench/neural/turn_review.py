"""E1285. Read E1284 with a separate review record in the interrupted job's slot."""
from argparse import ArgumentParser
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_aligned
from turn_course_read import read
import turn_exact as exact
from turn_exact_read import assemble
from checkpoint_window import require


def aligned(rows, batch, source, stamp, offset, *, compact=None):
    require(batch['pin'] == source and batch['offset'] == offset and
            batch['evidence'] == dict(worker=stamp, aligned=turn_aligned.digest()), 'Wrong aligned replay')
    require(len(rows) == exact.game.BATCH*len(exact.game.FIELD), 'Partial cohort for aligned run')
    selected = []
    seen = 0
    for old, new in zip(rows, batch['rows'], strict=True):
        affected = bool(exact.discrepancies(old)['maximum'])
        if compact is not None and affected:
            require(len(selected) < len(compact), 'Missing prechecked group')
            # Both layouts have already been checked for this position.
            # Reverify the complete selected group under the same guard.
            change = exact.reconcile(old, compact[len(selected)])
        else:
            change = exact.reconcile(old, new)
        seen += sum(new[a]['counts'].get(k, 0) for a in exact.game.ARMS for k in ('live','sample'))
        if affected:
            selected.append(new if compact is None else compact[len(selected)])
        else:
            require(not change, 'Position control diverged')
    require(seen == batch['seen'] and 0 < batch['unique'] <= seen, 'Wrong aligned row budget')
    require(compact is None or len(compact) == len(selected), 'Wrong selection size')
    return dict(rows=selected, elapsed=batch['elapsed'])


# First rejection in each interrupted job. On restart B128 required
# both layouts, so track it separately in the full list.
INTERRUPTED = {('a', 16): 112, ('a', 32): 80, ('b', 16): 112, ('b', 32): 32}
ALIGNED = {(g, n) for (g, _), n in INTERRUPTED.items()} | {('b', 128)}


def diagnose(directory, original):
    # A80's first rejected compact run reproduced on a diagnostic pass.
    # Check this rejected sample but never substitute it in the results.
    rejected = read(directory/'turn-investigate-e1284-a-32'/'80.json',
                    '986515dc896ee1fe52c2280d757727f1ee59cf7638244fabd7f524c9ad019d0d')
    excluded = [r for r in original if exact.discrepancies(r)['maximum']]
    failures = 0
    for a, b in zip(excluded, rejected['rows'], strict=True):
        if (a['index'], a['corp']) == (95, 'hard'):
            require(all(a[k] == b[k] for k in ('grid','index','corp')) and
                    all(exact.audit(a[k], b[k]) is None for k in exact.game.ARMS),
                    'Rejected replay changed the game')
            p, q = (r['two']['roots'][17] for r in (a,b))
            require(p['turn'] == q['turn'] == 18 and p['chosen'] == q['chosen'] == 8
                    and abs(p['probability'][0]-q['probability'][0]) > exact.LIMIT,
                    'Missing numerical discrepancy')
            failures += 1
        else:
            exact.reconcile(a, b)
    require(failures == 1, 'Missing excluded group')


def rejected_probability(old, new):
    """Retain the failed audit as evidence, never as an accepted result."""
    try:
        exact.reconcile(old, new)
    except ValueError as error:
        if str(error) == 'Changed live proposal on replay':
            return True
        raise
    return False


def paired_restart(directory, original, full):
    """B128 has both complete replays. Require an accepted six-arm group
    at each position, and identical outcomes across layouts on all arms.
    Prefer the first (compact) procedure wherever it passed.
    """
    compact = read(directory/'turn-investigate-e1284-b-32'/'128.json',
                   '75598549a42de7736c73fe36a3155247fd25cf9f4f55aff6a9216cd84f18b02e')
    rows = [r for r in original if exact.discrepancies(r)['maximum']]
    larger = [r for ref,r in zip(original, full['rows'], strict=True) if exact.discrepancies(ref)['maximum']]
    chosen, refused_small, refused_large = [], set(), set()
    for old, a, b in zip(rows, compact['rows'], larger, strict=True):
        key = (old['index'], old['corp'])
        first_bad = rejected_probability(old, a)
        second_bad = rejected_probability(old, b)
        require(not (first_bad and second_bad), 'No verified replay')
        if first_bad:
            refused_small.add(key)
        if second_bad:
            refused_large.add(key)
        for arm in exact.game.ARMS:
            require(all(a[arm][k] == b[arm][k] for k in ('winner','kind')), 'Layout-dependent outcome')
            if second_bad:
                require(exact.audit(old[arm], a[arm]) is None and exact.audit(old[arm], b[arm]) is None,
                        'Changed live history on compact fallback')
        chosen.append(b if first_bad else a)
    require(refused_small == {(141,'guarded'), (143,'medium')} and refused_large == {(141,'medium')},
            'Unexpected set of rejected groups')
    return chosen


def interrupted(grid, first, directory, offsets, pin, source, stamp, rows):
    blocked = INTERRUPTED[grid, first]
    tag = f'{grid}-{first}'
    review = read(directory/f'turn-review-e1285-{tag}.json', pin)
    require(review['source'] == source and review['evidence'] == stamp and
            review['blocked'] == blocked and set(review['files']) == set(map(str, offsets)),
            'Different inputs under review')
    batches = {}
    for offset in offsets:
        receipt = review['files'][str(offset)]
        if (grid, offset) not in ALIGNED:
            worker = 'exact' if offset < blocked else 'investigate'
            path = directory/f'turn-{worker}-e1284-{tag}'/f'{offset}.json'
            batches[offset] = read(path, receipt)
            continue
        original = [r for r in rows if r['grid'] == grid and offset <= r['index'] < offset+exact.game.BATCH]
        if (grid, offset) == ('a',80):
            diagnose(directory, original)
        second = read(directory/f'turn-aligned-e1285-{grid}-{offset}.json', receipt)
        both = paired_restart(directory, original, second) if (grid, offset) == ('b',128) else None
        batches[offset] = aligned(original, second, source, stamp, offset, compact=both)
    return batches


def report(directory, pins):
    from functools import partial
    reviewed = {tag: partial(interrupted, *tag) for tag in INTERRUPTED}
    return assemble(directory, pins, reviewed=reviewed)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('pins', nargs=16)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
