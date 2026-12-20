"""Check the paired multi-run results. Supply pilot paths to replay games."""
import argparse
import csv
import gzip
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent))
from nrdbHoldout import paired_interval

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--base', type=Path, help='stock game/ai.ts and engine at e54f24719')
parser.add_argument('--full', type=Path, help='updated game/ai.ts')
parser.add_argument('--one', type=Path, help='game/ai.ts with the horizon set to one run')
parser.add_argument('--seed', help='replay only this shuffle')
args = parser.parse_args()
if (args.full or args.one or args.seed) and not args.base:
    parser.error('replays require --base')

deals = {}
with gzip.open(here / 'deals.jsonl.gz', 'rt', encoding='utf-8') as stream:
    for deal in map(json.loads, stream):
        assert deal['seed'] not in deals
        deals[deal['seed']] = deal
pilots = {'before': args.base, 'after': args.full, 'one': args.one}
scores = {pilot: {} for pilot in pilots}
with gzip.open(here / 'results.csv.gz', 'rt', encoding='utf-8') as stream:
    for row in csv.DictReader(stream):
        pilot, seed = row['pilot'], row['seed']
        assert seed not in scores[pilot]
        assert row['win'] in ('0', '1')
        assert all(row[s] == deals[seed][s]['id'] for s in ('corp', 'runner'))
        assert row['firstDifference'] in ('identical', 'none', 'one', 'multi')
        assert (row['firstDifference'] == 'identical') == (row['differentKeys'] == '0')
        outcomes = ['laterGoal', 'earlierGoal', 'wonOtherwise', 'laterGoalAttemptFailed', 'noFurtherRun', 'switchedTarget']
        assert sum(int(row[k]) for k in outcomes) == int(row['multiPlanTurns'])
        scores[pilot][seed] = row

assert scores['before'].keys() == scores['after'].keys() == deals.keys()
assert len(deals) == 1830 and len(scores['one']) == 240
if args.seed and args.seed not in deals:
    parser.error('seed missing from manifest')

for panel in ('nrdb', 'reboot'):
    for reference in ('before', 'one'):
        selected = [k for k, row in scores[reference].items() if row['panel'] == panel]
        count = 120 if reference == 'one' else (960 if panel == 'nrdb' else 870)
        assert len(selected) == count
        assert all(scores['after'][k]['panel'] == panel for k in selected)
        wins = [{k for k in selected if scores[p][k]['win'] == '1'} for p in (reference, 'after')]
        old, new = wins
        gained, lost = len(new - old), len(old - new)
        delta, lo, hi = paired_interval(len(selected), gained, lost)
        print(f'{panel} {reference} → after, {len(old)} → {len(new)} wins in {len(selected)} pairs, '
              f'{gained} gained, {lost} lost, {delta:+.2f} pp [{lo:+.2f}, {hi:+.2f}]')

# nrdbTour accepts complete lists from either card pool. Running its
# stock copy keeps the engine fixed even when the Runner changes.
for pilot, file in pilots.items():
    if not file:
        continue
    keys = [k for k in scores[pilot] if not args.seed or k == args.seed]
    if not keys:
        print(pilot, 'has no comparison for this seed')
        continue
    base = args.base.resolve()
    env = dict(os.environ, CORP_PILOT=str(base), RUNNER_PILOT=str(file.resolve()))
    with TemporaryDirectory() as directory:
        manifest = Path(directory) / 'games.jsonl'
        for i in range(0, len(keys), 40):
            batch = keys[i:i + 40]
            manifest.write_text(''.join(json.dumps(deals[k]) + '\n' for k in batch), encoding='utf-8')
            out = subprocess.check_output(
                [here.parents[1] / 'with-bun', 'bun', '--smol', 'bench/nrdbTour.ts', 'play', str(manifest)],
                cwd=base.parent, env=env, text=True,
            )
            games = list(map(json.loads, out.splitlines()))
            assert [game['seed'] for game in games] == batch
            for game in games:
                key = game['seed']
                expected = scores[pilot][key]
                actual = (game['winner'] == 'runner', game['turns'], game['condition'] == 'flatline')
                assert actual == tuple(int(expected[k]) for k in ('win', 'turns', 'flatline')), (pilot, key)
    print(f'Replayed {len(keys)} {pilot} games')
