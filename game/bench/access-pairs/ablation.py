"""Compare full games with and without the new branches through observations."""
import argparse
import csv
import gzip
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from verify import count, here, paired_interval


def read_rows():
    with gzip.open(here / 'deals.jsonl.gz', 'rt') as f:
        deals = {d['seed']: d for d in map(json.loads, f) if d['panel'] != 'cross'}
    rows = {seed: {} for seed in deals}
    for name in ('results', 'ablation'):
        with gzip.open(here / (name + '.csv.gz'), 'rt') as f:
            for row in csv.DictReader(f):
                if name == 'results' and row['panel'] == 'cross':
                    continue
                k = row['seed']
                arm = row['arm'] if name == 'results' else 'control'
                assert arm not in rows[k] and row['panel'] == deals[k]['panel']
                assert row['win'] in ('0', '1', '')
                rows[k][arm] = row
    assert all(set(r) == {'before', 'control', 'after'} for r in rows.values())
    return deals, rows


def report(deals, rows):
    panels = {p: [k for k, d in deals.items() if d['panel'] == p] for p in ('nrdb', 'reboot', 'adam')}
    panels['adam-all'] = [k for k, d in deals.items() if 'adam' in d['runner']['identity']]
    for panel, keys in panels.items():
        stalled = [k for k in keys if any(r['win'] == '' for r in rows[k].values())]
        print(panel, len(keys), 'deals; unfinished', stalled)
        keys = [k for k in keys if k not in stalled]
        arms = ('before', 'control', 'after')
        wins = [{k for k in keys if rows[k][a]['win'] == '1'} for a in arms]
        for a, winners in zip(arms, wins):
            metrics = ('flatline', 'turns', 'runs', 'successful', 'jack', 'accesses',
                       'steals', 'hq', 'rd', 'remote', 'archives', 'laterSteals')
            print(a, len(winners), 'wins', {m: sum(int(rows[k][a][m]) for k in keys) for m in metrics})
        for i, (a, b) in enumerate(zip(arms, arms[1:])):
            changed = sum(rows[k][a]['trace'] != rows[k][b]['trace'] for k in keys)
            gained, lost = len(wins[i + 1] - wins[i]), len(wins[i] - wins[i + 1])
            print(a, '→', b, changed, 'different traces,', gained, 'gained,', lost,
                  'lost, delta and score interval', paired_interval(len(keys), gained, lost))


def replay(deals, rows, base, control, seed):
    keys = [seed] if seed else list(deals)
    with TemporaryDirectory() as tmp:
        manifest = Path(tmp) / 'deals.jsonl'
        for i in range(0, len(keys), 40):
            group = keys[i:i + 40]
            manifest.write_text(''.join(json.dumps(deals[k]) + '\n' for k in group))
            out = subprocess.check_output([here.parents[1] / 'with-bun', 'bun', '--smol',
                here / 'play.mjs', base, control, manifest], text=True)
            games = list(map(json.loads, out.splitlines()))
            assert [g['seed'] for g in games] == group
            for k, game in zip(group, games):
                for field, val in count(game).items():
                    if field != 'cpuUs':
                        assert str(val) == rows[k]['control'][field], (k, field)
    print('Verified', len(keys), 'control games')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--base', type=Path)
    parser.add_argument('--control', type=Path)
    parser.add_argument('--seed')
    args = parser.parse_args()
    deals, rows = read_rows()
    report(deals, rows)
    if args.base or args.control or args.seed:
        if not (args.base and args.control):
            parser.error('replaying requires --base and --control')
        replay(deals, rows, args.base, args.control, args.seed)
