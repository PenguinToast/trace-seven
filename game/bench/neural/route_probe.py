"""Measure the intervention on frozen self-play before spending a PPO budget."""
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
from learning import Sequence
from model import batch_rows, load, schema
from panel import digest
from routes import FEATURES, Routes
from styles import SITES, check_ice_style, ice_assignment, ice_prevalence
from train import reference_hash
from workers import WorkerPool


def summarize(trajectories, jobs, outcomes, spec, rules, seed):
    # Keep each pair together. Run choices within a game are correlated.
    found = set()
    for t in trajectories:
        i = t.job
        if i in found or not t or not outcomes[i].get('winner'):
            raise ValueError('Expected one complete Runner trajectory per game')
        found.add(i)
        rows = [s[0] for s in t]
        seq = Sequence(rows, int(rows[-1][3]))
        winner = outcomes[i]['winner']
        if rows[0][4] != 1 or (seq.result == 1) != (winner == 'runner'):
            raise ValueError('Invalid Runner seat or reward')
        idx = jobs[i]['index']
        preferred = SITES[ice_assignment(seed, idx).index(3)]
        sites = ice_prevalence([(i, seq)], jobs, seed, spec)[preferred]['servers']
        chosen, offered = Counter(), Counter()
        menus = [row for row in rows if row[1] > 1 and row[7] == 2]
        for at in range(0, len(menus), 128):
            batch = menus[at:at+128]
            bits = rules.features(*batch_rows(batch, torch.device('cpu'), spec))
            picks = bits[torch.arange(len(batch)), [int(r[2]) for r in batch]]
            chosen.update(dict(zip(FEATURES, picks.sum(0).tolist())))
            offered.update(dict(zip(FEATURES, bits.sum((0, 1)).tolist())))
        yield dict(index=idx, preferred=preferred, sites=sites, chosen=chosen, offered=offered,
                   winner=winner, steps=outcomes[i]['steps'])
    if found != set(range(len(jobs))):
        raise ValueError('Missing or capped trajectory')


def contrast(base, treatment):
    def index(rows):
        by_game = {r['index']: r for r in rows}
        if not by_game or len(by_game) != len(rows):
            raise ValueError('Missing or repeated game')
        return by_game
    a, b = index(base), index(treatment)
    if a.keys() != b.keys() or any(a[i]['preferred'] != b[i]['preferred'] for i in a):
        raise ValueError('Mismatched assignments')
    def summarize_arm(rows):
        by_site = {}
        for name in (*SITES, 'preferred'):
            sites = [r['sites'][r['preferred'] if name == 'preferred' else name] for r in rows]
            by_site[name] = {k: sum(s[k] for s in sites) for k in sites[0]}
        features = {k: {f: sum(r[k].get(f, 0) for r in rows) for f in FEATURES} for k in ('offered', 'chosen')}
        return dict(wins=sum(r['winner'] == 'runner' for r in rows), sites=by_site, **features)
    return dict(games=len(a), baseline=summarize_arm(base), intervention=summarize_arm(treatment),
                lost=sum(a[i]['winner'] == 'runner' and b[i]['winner'] == 'corp' for i in a),
                gained=sum(a[i]['winner'] == 'corp' and b[i]['winner'] == 'runner' for i in a))


def run(args):
    if not args.deals or args.deals.startswith('confirm') or args.amount <= 0:
        raise ValueError('Use a fresh self-play prefix and a positive intervention')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    spec = schema(2, args.runtime)
    rules = Routes(spec['cardIds'])
    net, current = load(args.checkpoint, spec, 'cpu')
    rival, prior = load(args.past, spec, 'cpu')
    check_ice_style(args.amount, 0., 'past', current, prior)
    if current['metadata']['games'] <= prior['metadata']['games']:
        raise ValueError('Select a strictly earlier in-lane opponent')
    config = dict(pool='varied', seed=args.deals, runtime=args.runtime, workers=args.workers,
                  parallel=args.parallel, binary=True, headless=True, selective=True,
                  deterministic=True, maxSteps=3000, version=2)
    plan = dict(checkpoint=digest(args.checkpoint), past=digest(args.past), teacher_free=current['metadata']['teacher_free'],
                config=config, amount=args.amount, games=args.games, seed=args.seed,
                runtime=runtime_identity(args.runtime), torch=str(torch.__version__),
                reference=reference_hash(), analysis=digest(Path(__file__)))
    args.directory.mkdir(parents=True, exist_ok=False)
    (args.directory / 'plan.json').write_text(json.dumps(plan, indent=2), encoding='utf8')
    rows = [[], []]
    with WorkerPool() as pool, (args.directory / 'results.jsonl').open('x', encoding='utf8') as out:
        for start in range(0, args.games, args.parallel):
            jobs = [dict(index=i, runner='net', corp='past') for i in range(start, min(start+args.parallel, args.games))]
            for arm, amount in enumerate((0., args.amount)):
                torch.manual_seed(args.seed)
                outcomes, t = play(dict(config, pastIceStyle=amount), jobs, dict(net=net, past=rival),
                                   sample=True, record=True, pool=pool)
                for result in summarize(t, jobs, outcomes, spec, rules, args.deals):
                    rows[arm].append(result)
                    print(json.dumps(dict(result, amount=amount)), file=out)
                out.flush()
                print(len(rows[arm]), 'games at', amount, flush=True)
    result = contrast(*rows)
    (args.directory / 'report.json').write_text(json.dumps(result, indent=2), encoding='utf8')
    print(json.dumps(result))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory', type=Path)
    p.add_argument('--checkpoint', type=Path, required=True)
    p.add_argument('--past', type=Path, required=True)
    p.add_argument('--amount', type=float, default=2.)
    p.add_argument('--games', type=positive, default=192)
    p.add_argument('--parallel', type=positive, default=96)
    p.add_argument('--workers', type=positive, default=4)
    p.add_argument('--seed', type=int, default=17)
    p.add_argument('--deals', default='route-probe-a')
    p.add_argument('--runtime', default='node')
    run(p.parse_args())
