"""Count exact transcript reuse separately from matched deals on verified local Scratch runs.

From game/ pass completed learner folders in attribution order, e.g.
selfplay_overlap.py .neural/pair-e670/graph/a-graph .neural/entropy-e672/graph/a-graph
--live includes only fully logged saved updates, even while the next one is running.
Resumed folders contribute only the suffix they executed. Include the earlier
folder separately to count those games once. This never loads a model or starts a simulator.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from span_transcripts import accepted
from stream_fixture import require


def completed(raw):
    """Freeze the log at the last complete timer, written after checkpoint publication."""
    rows = [json.loads(line) for line in raw.rpartition(b'\n')[0].splitlines()]
    stop = max((i + 1 for i, row in enumerate(rows) if 'total_s' in row), default=0)
    return rows[:stop]


def records(folder, *, live=False):
    from native_trial import records as training_log, summarize_updates
    args = json.loads((folder/'args.json').read_bytes())
    source = Path(args['workload']).read_bytes()
    rounds = json.loads(source)['rounds']
    start = args['start_iteration']
    require(sha256(source).hexdigest() == args['workload_sha256'] and type(start) is int
            and 0 <= start < len(rounds) == args['iterations'] and args['stream_audit'], 'Incomplete workload')
    if start:
        checkpoint = Path(args['resume'])
        require(checkpoint.stem == f'{start-1:04d}'
                and sha256(checkpoint.read_bytes()).hexdigest() == args['resume_sha256']
                and not any((folder/f'{i:04d}.pt').exists() for i in range(start)), 'Unbound or copied prefix')
    rows = completed(folder.with_suffix('.log').read_bytes()) if live else training_log(folder)
    times = [r['total_s'] for r in rows if 'total_s' in r]
    stop = start+len(times) if live else len(rounds)
    require(times and all(t > 0 for t in times) and stop <= len(rounds), 'Missing or extra updates')
    specs = [dict(r, parallel=args['parallel']) for r in rounds[start:stop]]
    summarize_updates(folder, rows, specs, 'scratch', sum(times), run_history=True,
                      access_links=True, current_links=True, start=start)
    for i, spec in enumerate(specs, start):
        file = folder/f'{i:04d}.pt'
        require(file.is_file() and file.stat().st_size, 'Missing saved update')
        audit = json.loads(file.with_suffix('.audit.json').read_bytes())
        for j, (digest, _, _, _) in enumerate(accepted(audit, spec['games'])):
            lists = tuple((d['identity'], tuple(sorted(d['cards'].items()))) for d in spec['pairs'][j])
            # Compact the two registered lists before retaining hundreds of thousands of deals.
            key = sha256(json.dumps(lists, separators=(',', ':')).encode()).digest()
            yield (spec['seed'], j, key), digest, i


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
    p.add_argument('--live', action='store_true')
    args = p.parse_args()
    folders = args.folders
    require(len({f.resolve() for f in folders}) == len(folders), 'Repeated path')
    print(json.dumps(count((str(f), records(f, live=args.live)) for f in folders)))
