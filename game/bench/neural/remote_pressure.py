"""Compare a Runner with the matched Hard Runner on a development panel with --run-audit."""
import argparse
from collections import Counter
import json
from math import sqrt
from pathlib import Path
from statistics import mean, stdev
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from scorecard import FINAL, TRANSFER, Z, load, read_rows


def game_counts(outcome):
    """Count turns, never infer a sequence from two different sites or a hidden card."""
    turns = outcome['runAudit']['opportunities']
    counts = Counter(games=1, wins=int(outcome.get('winner') == 'runner'),
                     capped=int('step_cap' in outcome), main_turns=len(turns))
    previous = -1
    for row in turns:
        sites = row['sites']
        if row['turn'] <= previous or row['clicks'] <= 0:
            raise ValueError('Expected one first actionable menu per recorded Runner turn')
        previous = row['turn']
        if not sites:
            continue
        names = {s['server'] for s in sites}
        if len(names) != len(sites) or any(not s['server'].startswith('remote') or s['ice'] < 1
                                           or s['advancement'] < 1 for s in sites):
            raise ValueError('Expected distinct advanced, protected remotes')
        first = row['first']
        counts['eligible'] += 1
        counts['immediate'] += first['kind'] == 'run' and first.get('server') in names
        counts['attempted'] += any(s['attempts'] for s in sites)
        counts['accessed'] += any(s['accesses'] for s in sites)
        counts['stole'] += any(s['steals'] for s in sites)
        counts['points'] += sum(s['stolenPoints'] for s in sites)
        counts['declared_and_accessed'] += any(s['attempts'] and s['accesses'] for s in sites)
        counts['access_without_declaration'] += any(s['accesses'] and not s['attempts'] for s in sites)
        following = row['nextCorp']
        if following and following['complete']:
            counts['following'] += 1
            counts['next_score'] += following['scores'] > 0
            counts['next_site_score'] += any(site in names for site in following['servers'])
    return counts


def compare(group):
    """Keep empty games in the denominator. Average over opponents before estimating uncertainty."""
    if not group:
        raise ValueError('Missing Runner games')
    pilots = ('net', 'hard')
    totals = {p: Counter() for p in pilots}
    differences = {k: [] for k in ('wins', 'eligible', 'attempted', 'accessed', 'stole', 'points', 'next_site_score')}
    for games in group:
        for pair in games:
            for p in pilots:
                totals[p].update(pair[p])
        for k, values in differences.items():
            values.append(mean(pair['net'][k] - pair['hard'][k] for pair in games))
    paired = {}
    for k, values in differences.items():
        delta = mean(values)
        half = Z * stdev(values) / sqrt(len(group)) if len(values) > 1 else 0.
        paired[k] = dict(delta=delta, paired95=[delta-half, delta+half] if half else None)
    return dict(totals=totals, per_game=paired)


def analyze(folder):
    games = {}

    def rows():
        for row in read_rows([folder / (o+'.jsonl') for o in FINAL]):
            yield row
            if not row.get('run_audit'):
                raise ValueError('Missing --run-audit in development results')
            if row['runner'] in ('net', 'hard') and row['corp'] != 'net':
                games.setdefault((row['index'], row['corp']), {})[row['runner']] = game_counts(row['outcome'])

    settings, deals, opponents = load(rows(), 0, None, False)
    if not settings.get('run_audit') or set(opponents) != set(FINAL):
        raise ValueError('Expected an audited development panel with all four opponents')
    report = {}
    for name in (*TRANSFER, 'transfer', 'hard'):
        rivals = TRANSFER if name == 'transfer' else (name,)
        report[name] = compare([[games[i, o] for o in rivals] for i in range(len(deals))])
    return dict(settings=settings, groups=report)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('panel', type=Path)
    print(json.dumps(analyze(parser.parse_args().panel), allow_nan=False))
