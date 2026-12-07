"""Compare a Corp policy change on stock, Runner-only, Corp-only and two-sided swaps.

Run with the evaluation JSONL files from the four league runs in AI.md.
Each independent observation is one seed across all eight games.
"""
from collections import defaultdict
from math import sqrt
from statistics import mean, stdev
import fileinput
import json

arms = ("stock", "runner", "corp", "both")
policies = ("baseline,baseline", "new,baseline")


def paired_games(lines):
    games = defaultdict(dict)
    changes = {}
    for line in lines:
        row = json.loads(line)
        seed = row["seed"]
        sides = []
        for side in ("corp", "runner"):
            swaps = [s for s in row.get("swaps", []) if s["side"] == side]
            if swaps:
                sides.append(side)
                if len(swaps) != 3 or changes.setdefault((seed, side), swaps) != swaps:
                    raise ValueError(f"Inconsistent {side} replacements on {seed}")
        arm = "both" if len(sides) == 2 else sides[0] if sides else "stock"
        key = arm, row["variant"]
        deal = games[row["c"], seed]
        if key in deal:
            raise ValueError(f"Duplicate {key} on {seed}")
        if row["winner"] not in ("runner", "corp"):
            raise ValueError(f"Missing winner on {seed}")
        deal[key] = int(row["winner"] == "corp")

    if not games:
        raise ValueError("No games")
    groups = defaultdict(list)
    expected = {(a, p) for a in arms for p in policies}
    for (corp, seed), deal in games.items():
        if deal.keys() != expected:
            raise ValueError(f"Expected four arms and both policy variants on {seed}")
        groups[corp].append(deal)
    return groups


def interval(values):
    # Normal approximation for paired differences in percentage points.
    delta = 100 * mean(values)
    if len(values) < 2:
        return f"{delta:+.2f} pp"
    margin = 1.96 * 100 * stdev(values) / sqrt(len(values))
    return f"{delta:+.2f} pp [{delta - margin:+.2f}, {delta + margin:+.2f}]"


def report(deals):
    gains = {}
    for arm in arms:
        earlier, current = ([d[arm, p] for d in deals] for p in policies)
        change = [b - a for a, b in zip(earlier, current)]
        gains[arm] = change
        print(f"  {arm:6} {sum(earlier)} → {sum(current)}  "
              f"+{change.count(1)}/-{change.count(-1)}  {interval(change)}")
    gap = [b - a for a, b in zip(gains["stock"], gains["both"])]
    print("  Both minus stock", interval(gap))


if __name__ == "__main__":
    for name, games in sorted(paired_games(fileinput.input()).items()):
        print(name, len(games), "seeds")
        report(games)
