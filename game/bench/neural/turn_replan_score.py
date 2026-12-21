"""Join the two E1212 grids, keeping each deck pairing in one cluster."""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from turn_replan import ARMS, FIELD, TURNS, audit, load, summary


SHARED = '132957a718932950b972ef76cae040591c6cf72c650918c7d7beae487b30dc9f'


def verify(row, *, shared=False):
    for arm in ARMS:
        sample = row[arm]
        require((sample['kind'] == 'terminal' and sample['winner'] in ('runner', 'corp')) or
                (sample['kind'] == 'invalid' and sample['winner'] is None and sample['steps'] == 3000),
                'Unexpected outcome')
        for j, root in enumerate(sample['roots']):
            expected = arm == 'adaptive' or (arm == 'first' and j == 0)
            require(j == root['round'] < 8 and root['clicks'] >= (1 if j else 2) and
                    len(set(root['moves'])) == len(root['moves']) == 2 and root['searched'] == expected,
                    'Changed search schedule')
            q = root['values'] if expected else None
            require(q is None or (len(q) == 2 and all(-1 <= v <= 1 for v in q)), 'Invalid action values')
            require(root['chosen'] == root['moves'][int(q is not None and q[1] > q[0])], 'Wrong action')
    if shared:
        require(row['first']['roots'][:1] == row['adaptive']['roots'][:1], 'Different shared forecast')
    require(row['initial'] == audit(row['sample'], row['first']) and
            row['revised'] == audit(row['first'], row['adaptive'], True), 'Misreported intervention')


def report(folder, tag):
    require(tag.isalnum(), 'Bad tag')
    all_rows, receipts, common, stats = [], {}, None, {}
    for grid in ('a', 'b'):
        directory = folder/f'turn-replan-e1212-{tag}-{grid}'
        raw = (directory/'result.json').read_bytes()
        receipts[grid] = sha256(raw).hexdigest()
        header = json.loads(raw)
        e = header['evidence']
        _, _, pins = load(grid)
        require(e['grid'] == grid and e['pins'] == pins and e['seed'] == f'turn-replan-e1212-{tag}-{grid}'
                and e['worlds'] == 2, 'Changed policy or schedule')
        shared = e['code']['turn_replan.py'] == SHARED
        if tag == 'shared':
            require(shared and e['games'] == 144 and e['batch'] == 24, 'Wrong locked repeat')
        meta = {k: v for k, v in e.items() if k not in ('grid', 'pins', 'seed')}
        require(common is None or common == meta, 'Incompatible grids')
        common = meta
        n, batch = e['games'], e['batch']
        require(0 < batch <= n <= 144 and not n % batch and not n % 2, 'Invalid grid')
        chunks, rows = {}, []
        for offset in range(0, n, batch):
            name = f'{offset}.json'
            raw = (directory/name).read_bytes()
            chunks[name] = sha256(raw).hexdigest()
            part = json.loads(raw)
            expected = [(i, f, TURNS[(i+int(grid == 'b')) % 2])
                        for i in range(offset, offset+batch) for f in FIELD]
            require([(r['index'], r['corp'], r['turn']) for r in part] == expected, 'Wrong jobs')
            for row in part:
                verify(row, shared=shared)
            rows.extend(part)
        require(chunks == header['files'] and summary(rows) == header['summary'], 'Changed panel')
        counts = header['counts']
        deployed = {k: v['live'] + v.get('sample', 0) for k, v in counts.items()}
        if shared:
            deployed['adaptive'] += counts['first'].get('sample', 0)
        stats[grid] = dict(seconds=header['by_arm'], counts=counts, standalone_rows=deployed)
        all_rows.extend(rows)
    roots = [r['adaptive']['roots'] for r in all_rows]
    return dict(results=receipts, panels=summary(all_rows), compute=stats,
                lengths=Counter(map(len, roots)),
                missing=sum(x['values'] is None for seq in roots for x in seq),
                searched=sum(map(len, roots)),
                switched=sum(x['chosen'] != x['moves'][0] for seq in roots for x in seq[1:]))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('folder', type=Path)
    cli.add_argument('tag')
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
