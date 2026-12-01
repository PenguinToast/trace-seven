"""Fit kit advantages on per-deal differences in final match outcomes.

Use a shared ridge penalty and an override threshold selected on validation
deals only. Exclude unoffered choices (duplicates of the adaptive loadout).
"""
import argparse
import hashlib
import json
import statistics
from pathlib import Path

import torch

torch.set_num_threads(1)
parser = argparse.ArgumentParser()
parser.add_argument("input")
parser.add_argument("output")
args = parser.parse_args()
groups = [[], [], []]
seen = set()
with open(args.input) as fh:
    for line in fh:
        r = json.loads(line)
        key = (r["group"], r["tier"])
        if key in seen:
            raise ValueError(f"Duplicate example {key}")
        seen.add(key)
        bucket = int(hashlib.sha256(r["group"].encode()).hexdigest()[:8], 16) % 10
        groups[0 if bucket < 8 else 1 if bucket == 8 else 2].append(r)
train, valid, test = groups
labels = sorted({label for r in train for label in r["outcomes"]} - {"adaptive"})
if not labels or min(map(len, groups)) < 20:
    raise ValueError("Too few paired examples for independent training, validation and test")
print("Deals", [len(g) for g in groups], "finales", sum(len(r["outcomes"]) for g in groups for r in g))

def regress(penalty):
    result = {}
    for label in labels:
        rows = [r for r in train if label in r["outcomes"]]
        x = torch.tensor([r["x"] for r in rows], dtype=torch.float64)
        y = torch.tensor([r["outcomes"][label] - r["outcomes"]["adaptive"] for r in rows], dtype=torch.float64)
        ridge = torch.eye(x.shape[1], dtype=torch.float64) * penalty
        ridge[0, 0] = 0
        w = torch.linalg.solve(x.T @ x + ridge, x.T @ y)
        result[label] = [round(float(v), 8) for v in w]
    return result

def evaluate(rows, weights, threshold):
    diffs, changed = [], 0
    for r in rows:
        actual = r["outcomes"]
        label, score = "adaptive", threshold
        for choice in labels:
            if choice not in actual:
                continue
            x = sum(a*b for a, b in zip(weights[choice], r["x"], strict=True))
            if x > score:
                label, score = choice, x
        changed += int(label != "adaptive")
        diffs.append(actual[label] - actual["adaptive"])
    return {"n": len(diffs), "changed": changed, "gains": diffs.count(1), "losses": diffs.count(-1),
            "pp": round(100*statistics.mean(diffs), 3)}

best = None
for penalty in [10, 40, 120, 350]:
    weights = regress(penalty)
    for threshold in [0, .02, .04, .08, .12]:
        stats = evaluate(valid, weights, threshold)
        # Prefer fewer changes on ties.
        rank = (stats["gains"] - stats["losses"], -stats["changed"], penalty)
        if best is None or rank > best[0]:
            best = (rank, weights, threshold, penalty, stats)
_, weights, threshold, penalty, stats = best
print("Selected", penalty, threshold, stats)
for tier in (1, 4):
    print("Test", tier, evaluate([r for r in test if r["tier"] == tier], weights, threshold))
Path(args.output).write_text(json.dumps({"version": 1, "threshold": threshold, "weights": weights}, separators=(",", ":")) + "\n")
