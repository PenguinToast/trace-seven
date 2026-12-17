"""Measure how often recent and older in-lane opponents expose useful decisions."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from controls import runtime_identity
from model import load, schema
from panel import digest
from route_probe import summarize
from routes import Routes
from train import reference_hash
from workers import WorkerPool


def profiles(matches):
    totals = {}
    for seat in ('runner', 'corp'):
        group = [r for r in matches if r['seat'] == seat]
        chosen, offered = Counter(), Counter()
        wins = Counter()
        for r in group:
            chosen.update(r.get('chosen', {}))
            offered.update(r.get('offered', {}))
            if r['winner'] == seat:
                wins[r['reason']] += 1
        totals[seat] = dict(games=len(group), wins=sum(wins.values()), finishes=dict(wins),
                            steps=sum(r['steps'] for r in group))
        if seat == 'runner':
            totals[seat].update(chosen=dict(chosen), offered=dict(offered))
    return totals


def run(args):
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    spec = schema(2, args.runtime)
    rules = Routes(spec['cardIds'])
    net, current = load(args.checkpoint, spec, 'cpu')
    ancestry = current['metadata']['teacher_free']
    config = dict(pool='varied', seed=args.deals, runtime=args.runtime, workers=args.workers,
                  parallel=args.games, binary=True, headless=True, selective=True,
                  deterministic=True, maxSteps=3000, version=2)
    plan = dict(checkpoint=digest(args.checkpoint), past=[digest(p) for p in args.past], teacher_free=ancestry,
                config=config, games=args.games, seed=args.seed, runtime=runtime_identity(args.runtime),
                torch=str(torch.__version__), reference=reference_hash(), analysis=digest(Path(__file__)))
    args.directory.mkdir(parents=True, exist_ok=False)
    (args.directory / 'plan.json').write_text(json.dumps(plan, indent=2), encoding='utf8')
    lineups, report = {}, {}
    with WorkerPool() as pool, (args.directory / 'results.jsonl').open('x', encoding='utf8') as out:
        for path, expected in zip(args.past, plan['past'], strict=True):
            rival, prior = load(path, spec, 'cpu')
            step = prior['metadata']['games']
            if (type(ancestry) is not bool or prior['metadata']['teacher_free'] is not ancestry
                    or not 0 < step < current['metadata']['games'] or step in report or digest(path) != expected):
                raise ValueError('Choose distinct, earlier snapshots of the same learner')
            matches = []
            for seat in ('runner', 'corp'):
                jobs = [dict(index=i, runner='net' if seat == 'runner' else 'past',
                             corp='net' if seat == 'corp' else 'past') for i in range(args.games)]
                torch.manual_seed(args.seed)
                outcomes, paths = play(config, jobs, dict(net=net, past=rival),
                                       sample=True, record=True, pool=pool)
                if len(outcomes) != len(jobs) or any(not r.get('winner') for r in outcomes):
                    raise ValueError('An incomplete game would break the paired comparison')
                diagnostics = (list(summarize(paths, jobs, outcomes, spec, rules, args.deals))
                               if seat == 'runner' else [dict(index=i) for i in range(args.games)])
                for i, (game, trace) in enumerate(zip(outcomes, diagnostics, strict=True)):
                    matchup = (game['lists'], game['corp'], game['runner'])
                    if trace['index'] != i or game['i'] != i or lineups.setdefault(i, matchup) != matchup:
                        raise ValueError('Opponent policies saw different deals')
                    row = dict(game, **trace, seat=seat, rival=step)
                    matches.append(row)
                    print(json.dumps(row, allow_nan=False), file=out)
                out.flush()
            report[step] = profiles(matches)
            print(step, json.dumps(report[step]), flush=True)
    (args.directory / 'report.json').write_text(json.dumps(report, indent=2), encoding='utf8')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--checkpoint', type=Path, required=True)
    parser.add_argument('--past', nargs='+', type=Path, required=True)
    parser.add_argument('--deals', default='league-exposure-a')
    parser.add_argument('--runtime', default='bun')
    parser.add_argument('--seed', type=int, default=17)
    parser.add_argument('--workers', type=positive, default=3)
    parser.add_argument('--games', type=positive, default=64)
    run(parser.parse_args())
