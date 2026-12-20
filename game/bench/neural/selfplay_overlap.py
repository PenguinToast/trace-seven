"""Count exact transcript reuse separately from matched deals on verified local Scratch runs.

From game/ pass completed learner folders in attribution order, e.g.
selfplay_overlap.py .neural/pair-e670/graph/a-graph .neural/entropy-e672/graph/a-graph
--live includes only fully logged saved updates, even while the next one is running.
Resumed folders contribute only the suffix they executed. Include the earlier
folder separately to count those games once. This never loads a model or starts a simulator.

For matched learners in a single seat-pair schedule, --shared-updates
takes the count of intentionally identical initial updates per folder
(including zero for the control). Compare recorded action prefixes as
well as complete games, e.g. CONTROL CREDIT OFFER COMMON OWN
--shared-updates 0 1 0 0 2. Use each learner's final .choices.json.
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


def records(folder, *, live=False, paths=False):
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
        if paths:
            choices = json.loads(file.with_suffix('.choices.json').read_bytes())
            require(len(choices) == spec['games'], 'Incomplete choice table')
        for j, (digest, _, steps, passes) in enumerate(accepted(audit, spec['games'])):
            lists = tuple((d['identity'], tuple(sorted(d['cards'].items()))) for d in spec['pairs'][j])
            # Compact the two registered lists before retaining hundreds of thousands of deals.
            key = sha256(json.dumps(lists, separators=(',', ':')).encode()).digest()
            record = (spec['seed'], j, key), digest, i
            if paths:
                trace = choices[j]
                require(len(trace) == steps-passes > 0 and all(type(x) is int and x >= 0 for x in trace),
                        'Wrong encoded path length or action')
                yield (*record, trace)
            else:
                yield record


def joined(folder):
    """Follow one verified resume back to its uninterrupted prefix, once."""
    end = json.loads((folder/'args.json').read_bytes())
    cursor = end['start_iteration']
    if cursor:
        checkpoint = Path(end['resume'])
        prefix = checkpoint.parent
        base = json.loads((prefix/'args.json').read_bytes())
        changed = {'resume', 'resume_sha256', 'output', 'checkpoint', 'checkpoint_sha256',
                   'start_iteration', 'workload'}
        require(base['start_iteration'] == 0 and checkpoint.stem == f'{cursor-1:04d}'
                and prefix.resolve() != folder.resolve()
                and end['resume_sha256'] == sha256(checkpoint.read_bytes()).hexdigest()
                and all(base.get(k) == end.get(k) for k in (base.keys() | end.keys()) - changed),
                'Broken resume or changed recipe')
        last = -1
        for row in records(prefix, live=True, paths=True):
            if row[2] >= cursor:
                break
            last = row[2]
            yield row
        require(last == cursor-1, 'Missing committed prefix')
    yield from records(folder, paths=True)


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


def common_prefix(trace, earlier, identical):
    """Only compare histories of the same seat-visible engine on a matched deal."""
    n = next((i for i, (a, b) in enumerate(zip(trace, earlier)) if a != b),
             min(len(trace), len(earlier)))
    require((identical == (n == len(trace) == len(earlier)))
            and (n < min(len(trace), len(earlier)) or identical),
            'Choice path disagrees with referee or game boundary')
    return n


def credited_overlap(actions, audits, baseline, reference, *, cuts=None):
    """Exclude forced historical burn-in before counting coincident live moves.

    Row counts include singleton menus. No legal menu sizes are stored in an
    action tape. Equal move indices after the first divergence do not count.
    """
    cuts = {} if cuts is None else cuts
    stats = dict(same_as_control=0, same_continuations=0, same_rows=0,
                 common_live_prefix=0, common_burn_in=0)
    require(set(cuts) <= set(range(len(actions))), 'Invalid archived game')
    for j, (trace, audit, old, prior) in enumerate(zip(actions, audits, baseline, reference, strict=True)):
        identical = audit['digest'] == prior['digest']
        require(audit['deal'] == j == prior['deal'] and (not identical or audit == prior)
                and len(trace) == audit['steps']-audit['passes'] > 0
                and len(old) == prior['steps']-prior['passes'] > 0, 'Different game or invalid played rows')
        n = common_prefix(trace, old, identical)
        skip = cuts.get(j, 0)
        require(type(skip) is int and 0 <= skip <= n and skip < len(trace), 'Changed historical prefix')
        stats['common_live_prefix'] += n-skip
        stats['common_burn_in'] += skip
        if identical:
            stats['same_as_control'] += 1
            stats['same_continuations'] += int(skip > 0)
            stats['same_rows'] += n-skip
    return stats


def matched(runs, shared):
    """Charge a shared action prefix once even if several earlier forks followed it."""
    require(len(runs) == len(shared) >= 2 and not shared[0] and min(shared) >= 0, 'Wrong opening counts')
    out = {name: dict(games=0, rows=0, planned=0, planned_rows=0, repeated=0, prefix_rows=0)
           for name, _ in runs}
    require(len(out) == len(runs), 'Repeated run')
    deals, seen = set(), set()
    for group in zip(*(rows for _, rows in runs), strict=True):
        deal, _, iteration, _ = group[0]
        require(deal not in deals, 'Repeated control deal')
        deals.add(deal)
        prior = []
        for j, (key, digest, index, trace) in enumerate(group):
            require((key, index) == (deal, iteration), 'Changed deal or order')
            result = out[runs[j][0]]
            result['games'] += 1
            result['rows'] += len(trace)
            prefix = 0
            # Match only within this exact deal, never across a later
            # reconvergence or after an earlier changed move.
            for receipt, earlier in prior:
                prefix = max(prefix, common_prefix(trace, earlier, digest == receipt))
            if index < shared[j]:
                require(digest == group[0][1], 'Opening differs from control')
                result['planned'] += 1
                result['planned_rows'] += len(trace)
            else:
                result['repeated'] += int(prefix == len(trace))
                result['prefix_rows'] += prefix
            prior.append((digest, trace))
            seen.add(digest)
    require(deals and iteration >= max(shared), 'No post-opening games')
    return dict(distinct_deals=len(deals), distinct_transcripts=len(seen), runs=out)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folders', type=Path, nargs='+')
    p.add_argument('--live', action='store_true')
    p.add_argument('--shared-updates', type=int, nargs='+')
    p.add_argument('--join-resumes', action='store_true',
                   help='Include the original prefix of each completed matched learner')
    args = p.parse_args()
    require(not args.join_resumes or args.shared_updates is not None, 'Use with --shared-updates')
    folders = args.folders
    require(len({f.resolve() for f in folders}) == len(folders), 'Repeated path')
    if args.shared_updates is not None:
        require(not args.live, 'Compare completed runs only')
        settings = [json.loads((f/'args.json').read_bytes()) for f in folders]
        for k in ('workload_sha256', 'initial_sha256', 'exe', 'profile', 'seed', 'parallel'):
            require(len({s[k] for s in settings}) == 1, 'Changed matched schedule or profile: '+k)
        result = matched([(str(f), joined(f) if args.join_resumes else records(f, paths=True))
                          for f in folders], args.shared_updates)
    else:
        result = count((str(f), records(f, live=args.live)) for f in folders)
    print(json.dumps(result))
