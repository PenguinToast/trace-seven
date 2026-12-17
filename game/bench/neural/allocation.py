"""Allocate the next local training window by logged training time, independent of wins.

Run from game/ with an immutable copy of the neural driver and a verified
two-lane parent. No simulator, panel, training or optimizer code changes.
"""
import argparse
import json
import math
from pathlib import Path
import subprocess
import sys
import time


START = 131072
BLOCK = 2048
INTERVAL = 16384
MINIMUM = 4 * INTERVAL
LIMIT = 8 * INTERVAL
RATES = (2, 6, 12)
REPEATS = ('a', 'b')
FORK = 2 * BLOCK


def plan(root, runtime):
    common = ['--from-run', root/'long-e', '--at', START, '--imitation', root/'study'/'imit-v2.pt',
              '--rival', root/'long-d'/'imitation-049152.pt', '--eval-games', 144, '--games', 1024,
              '--workers', 16, '--parallel', 1024, '--runtime', runtime, '--binary', '--headless',
              '--persistent', '--bucket', '--bf16', '--deterministic', '--cuda-graphs',
              '--ordinary-beliefs', '--temperature', .6, '--resident']
    runs = {}
    for repeat in REPEATS:
        suite = 'imitation-rate-' + repeat
        for rate in RATES:
            name = f'{suite}-{rate}'
            opts = [root/name, *common, '--total', START + FORK, '--lane', 'imitation',
                    '--imitation-lr-scale', rate, '--deals', suite, '--control-cache', root/(suite+'-controls')]
            if rate != RATES[0]:
                opts.extend(['--initial-panels', root/f'{suite}-{RATES[0]}'])
            runs[name] = list(map(str, opts))
    runs['long-f'] = list(map(str, [root/'long-f', *common, '--total', START + LIMIT, '--lane', 'scratch',
                                    '--ready-ms', 0, '--deals', 'scale-f', '--control-cache', root/'long-f-controls']))
    return runs


def seconds(directory, lane, games):
    total = 0.
    for end in range(START+BLOCK, START+games+1, BLOCK):
        stamp = directory/f'{lane}-{end:06d}.json'
        row = json.loads(stamp.read_bytes())
        if (row['lane'] != lane or row['start'] + BLOCK != end or row['end'] != end or row['scheduled'] != BLOCK
                or not math.isfinite(row['seconds']) or row['seconds'] <= 0):
            raise ValueError(f'Invalid training time in {stamp}')
        total += row['seconds']
    return total


def another_interval(games, scratch, imitation):
    """Predict one more interval at the observed rate and stop nearest four to one."""
    if (not INTERVAL <= games <= LIMIT or games % INTERVAL
            or not all(math.isfinite(t) and t > 0 for t in (scratch, imitation))):
        raise ValueError('Invalid budget observation')
    return games < LIMIT and (games < MINIMUM or scratch * (1 + INTERVAL/(2*games)) < 4 * imitation)


def run(root, runtime, trainer):
    runs = plan(root, runtime)
    orders = list(runs)[:-1]
    if any((root/name).exists() for name in runs):
        raise FileExistsError('Use a new allocation directory for these named trials')

    def train(name, *extra):
        command = [sys.executable, '-B', '-u', str(trainer), *runs[name], *map(str, extra)]
        tag = name if not extra else f'{name}-{extra[-1]}'
        print(json.dumps(dict(start=time.time(), name=tag, command=command)), flush=True)
        with (root/(tag+'.out')).open('xb') as out, (root/(tag+'.err')).open('xb') as err:
            subprocess.run(command, stdout=out, stderr=err, check=True)
        print(json.dumps(dict(finish=time.time(), name=tag)), flush=True)

    # Alternate the higher rates' order. Each replicate needs its own
    # baseline first so both forks can reuse the identical starting panel.
    for step, (repeat, rates) in enumerate(zip(REPEATS, (RATES, (2, 12, 6)), strict=True), 1):
        train('long-f', '--until', START + step*INTERVAL)
        for rate in rates:
            train(f'imitation-rate-{repeat}-{rate}')
    imitation = sum(seconds(root/name, 'imitation', FORK) for name in orders)
    print(json.dumps(dict(imitation_s=imitation, folders=orders)), flush=True)
    games = MINIMUM
    while True:
        train('long-f', '--until', START + games)
        scratch = seconds(root/'long-f', 'scratch', games)
        more = another_interval(games, scratch, imitation)
        usage = dict(scratch_s=scratch, imitation_s=imitation, training_share=scratch/(scratch+imitation),
                     scratch_games=games, imitation_games=FORK*len(orders), continue_scratch=more)
        print(json.dumps(usage), flush=True)
        if not more:
            with (root/'long-f'/'allocation.json').open('x') as f:
                json.dump(usage, f, indent=2)
            return
        games += INTERVAL


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('--runtime', required=True)
    parser.add_argument('--trainer', type=Path, default=Path(__file__).with_name('scale.py'))
    parser.add_argument('--preview', action='store_true')
    args = parser.parse_args()
    if args.preview:
        print(json.dumps(plan(args.root, args.runtime), indent=2))
    else:
        run(args.root, args.runtime, args.trainer)
