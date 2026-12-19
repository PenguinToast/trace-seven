"""E565. Verify both lagged Runner forks and report paired development differences."""
import argparse
from functools import partial
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import baseline_plan as plan
import group_clock
import group_results
import phase_weight_results as paired


def protocol():
    return paired.protocol(study=plan, root=group_clock.BASELINE, prefix='baseline')


def report(attempt, controller=None):
    return group_results.grouped_report(attempt, controller, plan, protocol(), partial(paired.detail, study=plan),
                                        'Weighted is the .25 lagged Runner baseline. Contrasts subtract ordinary PPO.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
