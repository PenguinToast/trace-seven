"""E423 paired Scratch rotations with a frozen rival only on Corp seats.

Run from game/ with python -B bench/neural/corp_lag_results.py ATTEMPT [--controller LOG].
The pinned worker checks the actor on accepted tapes and the final checkpoint
metadata. This reader authenticates the archives, reconstructs both masks and
the same-arm checkpoint chain, and scores the paired development panels. It
never loads a model or substitutes a repaired simulator.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import corp_lag_plan as plan
import lagged_results as rotation


PROTOCOL = rotation.protocol_for(plan.CORP)


def report(attempt, controller=None):
    return rotation.report(attempt, controller, variant=plan.CORP)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
