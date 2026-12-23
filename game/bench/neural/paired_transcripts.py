"""Compare complete accepted game histories across matched Scratch trials.

By default use closed attempts and their terminal receipts. For an ongoing
E851 or E859 run, --published reads one authenticated prefix per device,
possibly at different update counts. Count actual game digests, including
singletons, separately from reuse of a schedule. Never start a simulation.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
import group_clock
import heads_replicates
import retire_rounds
from span_transcripts import accepted, evidence


def compare(rows, *, rounds=40, games=432, independent=False):
    paired, seen, counts = {}, set(), Counter()
    for lane, audit, update in rows:
        i = update['iteration']
        require(0 <= i < rounds and lane in ('lane0', 'lane1') and (i, lane) not in paired,
                'Unexpected update')
        results = list(accepted(audit, games))
        require(sum(r[3] for r in results) == update['forced_passes']
                and 0 < update['decisions'] <= sum(r[2]-r[3] for r in results), 'Invalid menu counts')
        paired[i, lane] = {row['deal']: result for row, result in zip(audit['checked'], results, strict=True)}
        counts[lane] += update['decisions']
        seen.update(x[0] for x in results)
    require(len(paired) == 2*rounds, 'Missing paired audit')
    matches = []
    for i in range(rounds):
        a, b = paired[i, 'lane0'], paired[i, 'lane1']
        same = [k for k in a if a[k][0] == b[k][0]]
        require(all(a[k] == b[k] for k in same), 'Conflicting receipts for identical history')
        matches.append(len(same))
    if independent:
        require(matches[0] < games, 'Repeated complete opening on independent streams')
    else:
        require(matches[0] == games, 'Different matched opening')
    return dict(accepted=2*games*rounds, distinct=len(seen), same_deal_histories=sum(matches),
                same_after_opening=sum(matches[1:]), matches=matches, decisions=dict(counts)), seen


def report(folders):
    seen = set()
    streams = {}
    attempts = set()
    for folder in folders:
        root = folder.parent.name
        sustained = root in ('cloud-circuit-e851', 'cloud-relay-e859', 'cloud-stride-e900', 'cloud-credit-e991', 'cloud-cache-e1027', 'cloud-sweep-e1100',
                             'cloud-sustain-e1148', 'cloud-grow-e1201', 'cloud-reach-e1239', 'cloud-ascent-e1268',
                             'cloud-summit-e1293', 'cloud-traverse-e1343', 'cloud-advance-e1442', 'cloud-voyage-e1505',
                             'cloud-line-e1534')
        require((sustained or root in group_clock.EARLY_ROOTS) and root not in attempts,
                'Expected distinct paired trials')
        attempts.add(root)
        if sustained:
            spec = study(root).protocol()
        else:
            spec = retire_rounds.window_reader(root).protocol()
        terminal = heads_replicates.receipts(folder/'campaign.log', folder, study=spec)
        label = root.split('-')[1]
        verified = json.loads((folder/(label+'.verified.json')).read_bytes())
        independent = sustained or root in (group_clock.STREAM, group_clock.FRONTIER)
        for job, device in zip(spec.seeds, verified['devices'], strict=True):
            require(job == device['job'] and device['archive'] == terminal[job]
                    and job not in streams, 'Wrong paired terminal report')
            if sustained:
                require(device['training']['lane0']['parent'] != device['training']['lane1']['parent'],
                        'Expected two different continuing policies')
            else:
                openings = device['openings']
                require((openings['lane0']['actions'] != openings['lane1']['actions']) is independent,
                        'Changed opening comparison')
            stats, found = compare(evidence(folder/(job+'.tar.gz'), device, rounds=spec.rounds),
                                   rounds=spec.rounds, independent=independent)
            require(all(device['training'][name]['decisions'] == n
                        and device['training'][name]['games']*2 == stats['accepted']
                        for name, n in stats['decisions'].items()), 'Wrong training counts')
            streams[job] = dict(stats, already_seen=len(seen & found))
            seen.update(found)
    return dict(accepted=sum(s['accepted'] for s in streams.values()), distinct=len(seen), streams=streams)


def study(root):
    if root == 'cloud-circuit-e851':
        import circuit_results
        return circuit_results
    if root == 'cloud-grow-e1201':
        import grow_results
        return grow_results
    if root == 'cloud-traverse-e1343':
        import traverse_results
        return traverse_results
    if root == 'cloud-voyage-e1505':
        import voyage_results
        return voyage_results
    if root == 'cloud-line-e1534':
        import line_results
        return line_results
    if root == 'cloud-advance-e1442':
        import advance_results
        return advance_results
    if root == 'cloud-summit-e1293':
        import summit_results
        return summit_results
    if root == 'cloud-ascent-e1268':
        import ascent_results
        return ascent_results
    if root == 'cloud-reach-e1239':
        import reach_results
        return reach_results
    if root == 'cloud-sustain-e1148':
        import sustain_results
        return sustain_results
    if root == 'cloud-sweep-e1100':
        import sweep_results
        return sweep_results
    if root == 'cloud-cache-e1027':
        import cache_results
        return cache_results
    if root == 'cloud-credit-e991':
        import credit_results
        return credit_results
    if root == 'cloud-stride-e900':
        import stride_results
        return stride_results
    if root == 'cloud-relay-e859':
        import relay_results
        return relay_results
    raise ValueError('Expected a sustained study')


def count_prefix(files, manifest, seen, games=432):
    """Count only final TS verdicts. Process an unmatched last lane too."""
    n = manifest['count']
    counts = Counter()
    for i in range(n):
        lane = 'lane'+str(i % 2)
        key = f'{lane}/{i//2:04d}'
        raw = files[key+'.ready.json']
        audit = files[key+'.audit.json']
        require(digest(raw) == manifest['markers'][key]
                and digest(audit) == json.loads(raw)['files']['.audit.json'], 'Wrong published verdict')
        for row in accepted(json.loads(audit), games):
            prior = seen.setdefault(row[0], row[1:])
            require(prior == row[1:], 'Conflicting outcome for the same transcript')
            counts[lane] += 1
    require(n > 0 and len(manifest['markers']) == n and sum(counts.values()) == n*games,
            'Incomplete published prefix')
    return dict(counts)


def published(folder):
    import published_window
    reader = study(folder.parent.name)
    jobs, course, scripts = reader._inputs(folder)
    seen, streams = {}, {}
    total = 0
    for job in jobs:
        files, window, sha = published_window.read(folder, job)
        run = reader._review(files, window, job, course, scripts)
        before = len(seen)
        counts = count_prefix(files, window, seen)
        require(counts == {k: r['games'] for k, r in run['training'].items() if r['games']}
                and sum(counts.values()) == run['games'], 'Training and verdict counts disagree')
        total += run['games']
        streams[job['name']] = dict(archive=sha, games=counts, added=len(seen)-before)
        del files
    return dict(accepted=total, distinct=len(seen), repeated=total-len(seen), streams=streams)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempts', type=Path, nargs='+')
    parser.add_argument('--published', action='store_true')
    args = parser.parse_args()
    paths = [p.resolve(strict=True) for p in args.attempts]
    if args.published:
        require(len(paths) == 1, 'Expected one sustained attempt')
        print(json.dumps(published(paths[0])))
    else:
        print(json.dumps(report(paths)))
