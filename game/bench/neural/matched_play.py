"""E545. Measure repeated play on matched training deals using only terminal evidence."""
import argparse
from collections import Counter
import json
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results
from dual_report import require
import heads_replicates as heads


def compare(files, rounds, games):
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
            require(not audit['replayed'] and not audit['disputed'] and len(moves) == games
                    and [r['deal'] for r in rows] == list(range(games)), 'Expected clean full audit')
            require(all(len(tape) == row['steps'] - row['passes'] > 0
                        for tape, row in zip(moves, rows)), 'Incomplete voluntary choices')
            return zip(moves, rows, strict=True)

        for (a, x), (b, y) in zip(lane(0), lane(1), strict=True):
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


def report(attempt):
    require(attempt.parent.name in ('cloud-trace-e513', 'cloud-order-e521'), 'Expected a matched study')
    study = curve_results.study_for(attempt.parent)
    jobs, _ = heads.plan(attempt.parent, study=study)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=study)
    result = {}
    for job in jobs:
        name = job['name']
        files, _ = heads.read_archive(attempt/(name+'.tar.gz'), job, receipts[name], extended=True, curve=True)
        result[name] = compare(files, study.rounds, 432)
        del files
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False))
