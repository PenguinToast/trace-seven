"""Count exact transcript reuse separately from matched deals on verified local Scratch runs.

From game/ pass completed learner folders in attribution order, e.g.
selfplay_overlap.py .neural/pair-e670/graph/a-graph .neural/entropy-e672/graph/a-graph
This accounting tool never loads a model or starts a simulator.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from span_transcripts import accepted
from stream_fixture import require


def records(folder):
    from native_trial import records as training_log, summary
    args = json.loads((folder/'args.json').read_bytes())
    source = Path(args['workload']).read_bytes()
    rounds = json.loads(source)['rounds']
    require(sha256(source).hexdigest() == args['workload_sha256'] and args['start_iteration'] == 0
            and len(rounds) == args['iterations'] > 0 and args['stream_audit'], 'Incomplete workload')
    specs = [dict(r, parallel=args['parallel']) for r in rounds]
    elapsed = sum(r['total_s'] for r in training_log(folder) if 'total_s' in r)
    require(elapsed > 0, 'Missing completed updates')
    summary(folder, specs, 'scratch', elapsed, run_history=True, access_links=True, current_links=True)
    for i, spec in enumerate(specs):
        file = folder/f'{i:04d}.pt'
        require(file.is_file() and file.stat().st_size, 'Missing saved update')
        audit = json.loads(file.with_suffix('.audit.json').read_bytes())
        for j, (digest, _, _, _) in enumerate(accepted(audit, spec['games'])):
            lists = tuple((d['identity'], tuple(sorted(d['cards'].items()))) for d in spec['pairs'][j])
            yield (spec['seed'], j, lists), digest, i


def count(runs):
    unique, deals = set(), set()
    output = {}
    for name, rows in runs:
        require(name not in output, 'Repeated run')
        games = same = first = repeated = 0
        for key, digest, iteration in rows:
            games += 1
            same += key in deals
            if digest in unique:
                repeated += 1
                first += iteration == 0
            unique.add(digest)
            deals.add(key)
        require(games > 0, 'Empty run')
        output[name] = dict(processed=games, repeated_deals=same, repeated_transcripts=repeated,
                            repeated_at_opening_update=first, new_transcripts=games-repeated)
    return dict(processed=sum(x['processed'] for x in output.values()),
                distinct_deals=len(deals), distinct_transcripts=len(unique), runs=output)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folders', type=Path, nargs='+')
    folders = p.parse_args().folders
    require(len({f.resolve() for f in folders}) == len(folders), 'Repeated path')
    print(json.dumps(count((str(f), records(f)) for f in folders)))
