"""Report paired successes, regressions and search coverage for each mode."""
import argparse
import json
import statistics
from collections import Counter, defaultdict

parser = argparse.ArgumentParser()
parser.add_argument('files', nargs='+')
parser.add_argument('--reference', default='stock')
parser.add_argument('--openings', action='store_true', help='summarize exhaustive first-action audits from proposalData.ts')
args = parser.parse_args()
if args.openings:
    modes = defaultdict(list)
    seen = set()
    for src in args.files:
        with open(src) as fh:
            for line in fh:
                row = json.loads(line)
                key = (row['group'], row['mode'])
                if key in seen:
                    raise ValueError(f"Duplicate opening {key} in {src}")
                seen.add(key)
                modes[row['mode']].append(row)
                modes['all'].append(row)
    for mode, rows in sorted(modes.items()):
        lost = [r for r in rows if not r['stock']]
        print(mode, len(rows), 'openings,', sum(r['size'] for r in rows), 'full branches,', len(lost), 'stock losses')
        for k in ('stock', 'prior', 'priorPick', 'ranked', 'rankedPick', 'pool'):
            print(f"  {k:10s} {sum(r[k] for r in rows)} total wins, {sum(r[k] for r in lost)} recovered")
    raise SystemExit

games = defaultdict(lambda: defaultdict(dict))
for src in args.files:
    with open(src) as fh:
        for line in fh:
            row = json.loads(line)
            cell = games[row['mode']][row['arm']]
            key = row['group']
            if key in cell:
                raise ValueError(f"Duplicate deal {key} in {src}")
            cell[key] = row

for mode, arms in games.items():
    ref = arms[args.reference]
    print(mode, len(ref), 'paired deals against', args.reference)
    for name, arm in arms.items():
        if set(ref) != set(arm) or not ref:
            raise ValueError(f"Unmatched deals for {name} / {mode}")
        wins = sum(g['win'] for g in arm.values())
        diff = [r['win'] - ref[k]['win'] for k, r in arm.items()]
        mean = statistics.mean(diff)
        se = statistics.stdev(diff) / len(diff)**.5 if len(diff) > 1 else float('nan')
        print(f"  {name:10s} {wins:4d} wins ({100*wins/len(arm):.1f}%) "
              f"+{diff.count(1)} / -{diff.count(-1)}    "
              f"{100*mean:+.1f} pp [ {100*(mean-1.96*se):+.1f}, {100*(mean+1.96*se):+.1f} ]")
        for seat in ('r', 'c'):
            rows = [r[seat] for r in arm.values()]
            windows = sum(s['windows'] for s in rows)
            if not windows:
                continue
            delays = sorted(ms for s in rows for ms in s['delays'])
            selected = Counter()
            for s in rows:
                selected.update(s['selected'])
            total = lambda col: sum(s[col] for s in rows)
            speed = f"{statistics.median(delays):.1f}/{delays[int(.95*len(delays))]:.1f}ms" if delays else 'n/a'
            print(f"    {seat} searched {total('searched')}/{windows}, changed {total('changed')}, "
                  f"continued {total('continued')}, p50/95 {speed}, {dict(selected)}")
            checked = sum(s.get('checked', 0) for s in rows)
            if checked:
                vetoed = sum(s.get('vetoed', 0) for s in rows)
                print(f"      terminal rechecks {checked}, vetoed {vetoed}, simulated branches {total('branches')}")
            offered = sum(s.get('extraOffered', 0) for s in rows)
            if offered:
                played = sum(s.get('extraPlayed', 0) for s in rows)
                print(f"      new lines shortlisted {offered}, selected {played}, simulated branches {total('branches')}")
        if any(r.get('kit') for r in arm.values()):
            print("    kits", dict(Counter(r.get("kit") for r in arm.values())))
        if next(iter(arm.values())).get('trace'):
            for i, phase in enumerate(['route', 'replan', 'kit']):
                decisions = [r['trace'][i] for r in arm.values() if i < len(r['trace'])]
                print(f"    {phase}: {sum(d['changed'] for d in decisions)}/{len(decisions)} changed, "
                      f"{sum(d['samples']==0 for d in decisions)} fallback")
