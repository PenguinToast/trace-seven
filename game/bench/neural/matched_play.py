"""Measure repeated play on matched deals from verified archives, without rerunning games."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results
from dual_report import digest, require
from dual_pair_report import checked_rollout, checked_round
import heads_replicates as heads


def recovered(files, stem, spec, *, peer_seed=None):
    """Bind recovered games to the final training marker. Never count provisional choices."""
    marker = json.loads(files[stem+'.ready.json'])
    for suffix in ('.json', '.choices.json', '.audit.json'):
        require(digest(files[stem+suffix]) == marker['files'][suffix], 'Changed accepted evidence')
    log = marker['log']
    update, = [r for r in log if 'iteration' in r]
    audit, = [r for r in log if 'verified' in r]
    epochs = [r['ppo'] for r in log if 'ppo' in r]
    require(len(epochs) == 2, 'Incomplete PPO')
    if peer_seed is None:
        checked_round(files, stem, spec, update, audit, epochs)
    else:
        # Check both seats before checking learner-only PPO exposure.
        from peer_results import checked_peer
        lane, step = stem.split('/')
        _, proof, rows = checked_rollout(files, stem, spec, update, audit)
        checked_peer(marker, peer_seed, lane, int(step), proof['checked'], rows, games=432)


def compare(files, rounds, games, *, records=None, schedule=None, peer_seed=None):
    """Compare the same deal in the two lanes. Matching winners alone says little."""
    require(files['lane0-workload.json'] == files['lane1-workload.json'], 'Different training deals')
    prefixes = []
    summary = Counter()
    for update in range(rounds):
        def lane(i):
            stem = f'lane{i}/{update:04d}'
            moves = json.loads(files[stem+'.choices.json'])
            audit = json.loads(files[stem+'.audit.json'])
            rows = sorted(audit['checked'], key=lambda r: r['deal'])
            if peer_seed is not None or audit['replayed'] or audit['disputed']:
                require(schedule is not None, 'Recovered games require a verified schedule')
                recovered(files, stem, schedule[update], peer_seed=peer_seed)
                summary['replaced'] += len(audit['replayed'])
            require(len(moves) == games and [r['deal'] for r in rows] == list(range(games)),
                    'Expected full audit')
            require(all(len(tape) == row['steps'] - row['passes'] > 0
                        for tape, row in zip(moves, rows)), 'Incomplete policy frames')
            return zip(moves, rows, strict=True)

        for (a, x), (b, y) in zip(lane(0), lane(1), strict=True):
            if records is not None:
                for row in (x, y):
                    # The referee hashes every ordered frame and action. The
                    # deal number is a slot in a workload, not part of play.
                    require(re.fullmatch('[0-9a-f]{64}', row['digest']) and row['winner'] in ('corp', 'runner'),
                            'Bad referee commitment')
                    records[(row['digest'], row['winner'], row['steps'], row['passes'])] += 1
            same = a == b and x == y
            if update == 0:
                require(same, 'Different trajectories before the first optimizer update')
                summary['opening'] += 1
                continue
            summary['later'] += 1
            summary['identical'] += same
            summary['same_winner'] += x['winner'] == y['winner']
            if not same:
                require(a != b, 'Identical choices but changed referee record')
                prefix = next((n for n, (u, v) in enumerate(zip(a, b)) if u != v), None)
                require(prefix is not None, 'One choice tape is a strict prefix')
                prefixes.append(prefix)
    return dict(summary, median_equal_choices_before_divergence=median(prefixes) if prefixes else None)


def report(attempt, *, records=None):
    require(attempt.parent.name in ('cloud-trace-e513', 'cloud-order-e521'), 'Expected a matched study')
    if attempt.parent.name == 'cloud-order-e521':
        import order_plan as plan
    else:
        import trace_plan as plan
    study = curve_results.study_for(attempt.parent)
    jobs, _ = heads.plan(attempt.parent, study=study)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=study)
    result = {}
    for job in jobs:
        name = job['name']
        files, _ = heads.read_archive(attempt/(name+'.tar.gz'), job, receipts[name], extended=True, curve=True)
        schedule = curve_results.schedule(files['lane0-workload.json'], name+'-0', plan, study)
        result[name] = compare(files, study.rounds, 432, records=records, schedule=schedule)
        del schedule
        del files
    return result


def overlap(current, previous):
    """Count every occurrence in the current workload once if it appeared before."""
    shared = current.keys() & previous.keys()
    return dict(games=current.total(), distinct=len(current), previous_games=previous.total(),
                previous_distinct=len(previous), shared_distinct=len(shared),
                seen_before=sum(current[k] for k in shared),
                frames=sum(n*(k[2]-k[3]) for k, n in current.items()),
                seen_before_frames=sum(current[k]*(k[2]-k[3]) for k in shared))


def peer_window(attempt, *, records=None):
    """Count only complete update pairs from the latest published E541 snapshots."""
    from bounded_replicates import PEER_GROUPS
    import peer_plan
    import window_archive
    require(attempt.parent.name in PEER_GROUPS, 'Expected an E541 attempt')
    plan = peer_plan.study(PEER_GROUPS[attempt.parent.name])
    study = curve_results.study_for(attempt.parent)
    jobs, _ = heads.plan(attempt.parent, study=study)
    log = (attempt/'campaign.log').read_text().splitlines()
    previous = Counter()
    result = {}
    for job in jobs:
        name = job['name']
        path = attempt/(name+'.tar.gz')
        manifest = window_archive.validate(path, job)
        count = manifest['count']
        require(count >= 2, 'No complete pair yet')
        with path.open('rb') as source:
            sha = hashlib.file_digest(source, 'sha256').hexdigest()
        # Publication can race the reader. Only use a published generation and
        # require the same bytes, including its validated manifest, on readback.
        prefix = name+(' completed ' if manifest['terminal'] else ' backed up ')
        require(any(line.removeprefix(prefix).split()[1:3] == [str(count), sha] for line in log
                    if line.startswith(prefix)), 'Unpublished snapshot')
        files, _ = heads.read_archive(path, job, sha, extended=True, curve=True)
        require(files['window.json'] == window_archive.encode(manifest), 'Snapshot changed while reading')
        schedule = curve_results.schedule(files['lane0-workload.json'], name+'-0', plan, study)
        current = Counter()
        paired = compare(files, count//2, 432, records=current, schedule=schedule, peer_seed=plan.SEEDS[name][0])
        result[name] = dict(sha256=sha, markers=count, unpaired_games=432*(count % 2),
                            paired=paired, overlap=overlap(current, previous))
        previous.update(current)
        del schedule, files
    if records is not None:
        records.update(previous)
    return result


def against(attempt, previous, *, reader=report):
    require(attempt.parent.name != previous.parent.name, 'Use two different studies')
    current, prior = Counter(), Counter()
    paired = reader(attempt, records=current)
    report(previous, records=prior)
    return dict(paired=paired, overlap=overlap(current, prior))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--against', type=Path, help='Earlier study to compare across all seats, deals and updates')
    parser.add_argument('--peer-window', action='store_true', help='Compare complete E541 pairs in current backups')
    args = parser.parse_args()
    reader = peer_window if args.peer_window else report
    result = against(args.attempt, args.against, reader=reader) if args.against else reader(args.attempt)
    print(json.dumps(result, allow_nan=False))
