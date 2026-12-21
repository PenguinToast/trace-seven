"""E1010. Exercise uninterrupted and sparse-resumed paired CPU learners.

From the primary operator game directory with the linked research sources
and pinned Bun on PATH, run anchor_rehearsal.py --deals --exe PATH.
"""
import argparse
from functools import partial
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import forecast_rehearsal as matched
import queue_anchor as worker
from span_window import _bind
import anchor_plan as plan
import anchor_rule


def fixture():
    return plan.parents.rename(*matched.fixture())


pair = partial(matched.pair, worker=worker)
rehearse = _bind(matched.rehearse, fixture=fixture, pair=pair, forecast_rule=anchor_rule)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--deals', action='store_true')
    cli.add_argument('--slot', type=int, choices=(0, 1))
    cli.add_argument('--count', type=int, choices=range(1, 9), default=5)
    args = cli.parse_args()
    rehearse(args.exe, range(2) if args.slot is None else [args.slot], args.count, args.deals, plan=plan)
