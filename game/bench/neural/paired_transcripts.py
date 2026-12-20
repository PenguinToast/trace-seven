"""Compare complete accepted game histories across closed matched Scratch trials.

Only read terminal receipts, reports and archives. Never inspect a moving
snapshot. Authenticated worker inputs and the common registered matchups
are checked at publication. Here we count actual game digests, including
singletons, separately from reuse of a schedule and its opening.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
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
        sustained = root == 'cloud-circuit-e851'
        require((sustained or root in group_clock.EARLY_ROOTS) and root not in attempts,
                'Expected distinct paired trials')
        attempts.add(root)
        if sustained:
            import circuit_results
            spec = circuit_results.protocol()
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
                        'Expected two different E849 starts')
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


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempts', type=Path, nargs='+')
    print(json.dumps(report([p.resolve(strict=True) for p in parser.parse_args().attempts])))
