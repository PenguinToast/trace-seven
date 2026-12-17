"""Paired late-game diagnostic. Both seats use the same frozen policy."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from model import load, schema
from workers import WorkerPool

VARIANTS = ('grip', 'installed', 'committed', 'open')
FIELDS = ('offered', 'played', 'attacked', 'ready', 'broke', 'stole', 'wonFirstTurn')


def report(rows):
    # The unit is a matched position, not an individual action.
    counts = {}
    for mode in VARIANTS:
        trials = [r[mode] for r in rows]
        if any(t['exercise']['variant'] != mode for t in trials):
            raise ValueError('Mixed exercise variants')
        counts[mode] = {key: sum(t['exercise'][key] for t in trials) for key in FIELDS}
        counts[mode].update(games=len(rows), wins=sum(t.get('winner') == 'runner' for t in trials),
                            capped=sum(not t.get('winner') for t in trials))
    for row in rows:
        def matchup(x):
            e = x['exercise']
            return (x['lists'], e['guard'], e['breaker'], e['turn'])
        if any(matchup(row[v]) != matchup(row['grip']) for v in VARIANTS):
            raise ValueError('Different lists, guard, breaker or start turn across a pair')
    pairs = {}
    for mode in ('installed', 'committed', 'open'):
        outcomes = Counter((row['grip']['exercise']['wonFirstTurn'], row[mode]['exercise']['wonFirstTurn'])
                           for row in rows)
        pairs[mode] = dict(both=outcomes[True, True], grip_only=outcomes[True, False],
                           variant_only=outcomes[False, True], neither=outcomes[False, False])
    return dict(counts=counts, first_turn_pairs=pairs)


def run(args):
    torch.set_num_threads(2)
    torch.manual_seed(args.seed)
    torch.use_deterministic_algorithms(True)
    model = load(args.checkpoint, schema(2, args.runtime), 'cpu')[0].eval()
    config = dict(pool=args.pool, seed=args.deals, parallel=args.parallel, workers=args.workers, maxSteps=3000,
                  runtime=args.runtime, binary=True, headless=True, selective=True, temperature=args.temperature)
    jobs = [dict(index=i, runner='net', corp='net') for i in range(args.games)]
    rows = [dict(index=i) for i in range(args.games)]
    with args.checkpoint.open('rb') as fp:
        digest = hashlib.file_digest(fp, 'sha256').hexdigest()
    args.directory.mkdir(parents=True, exist_ok=False)
    plan = dict(**config, games=len(jobs), policy_seed=args.seed, checkpoint=digest, variants=VARIANTS)
    (args.directory / 'plan.json').write_text(json.dumps(plan, indent=2), encoding='utf8')
    with WorkerPool() as pool:
        for mode in VARIANTS:
            results, trajectories = play(dict(config, breakerProbe=mode), jobs, {'net': model},
                                          sample=True, pool=pool)
            if trajectories or len(results) != len(jobs):
                raise ValueError('Expected one result per deal and no training data')
            for i, result in enumerate(results):
                if result['i'] != i or 'exercise' not in result:
                    raise ValueError('Missing or misaligned diagnostics')
                rows[i][mode] = result
    summary = report(rows)
    with (args.directory / 'deals.jsonl').open('x', encoding='utf8') as fp:
        for row in rows:
            print(json.dumps(row, allow_nan=False), file=fp)
    (args.directory / 'summary.json').write_text(json.dumps(summary, indent=2), encoding='utf8')
    print(json.dumps(summary))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--checkpoint', type=Path, required=True)
    parser.add_argument('--pool', choices=('standard', 'varied'), default='varied')
    parser.add_argument('--games', type=positive, default=128)
    parser.add_argument('--parallel', type=positive, default=64)
    parser.add_argument('--workers', type=positive, default=2)
    parser.add_argument('--deals', default='breaker-probe-a')
    parser.add_argument('--temperature', type=float, default=.6)
    parser.add_argument('--seed', type=int, default=17)
    parser.add_argument('--runtime', default='bun')
    run(parser.parse_args())
