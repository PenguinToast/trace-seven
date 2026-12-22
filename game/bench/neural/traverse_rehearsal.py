"""E1343. Replay the interrupted dual-lane course on CPU.

Use traverse_rehearsal.py --exe WINDOWS_ACTOR --deals from the operator.
Only E849 synthetic weights enter these two temporary workers.
"""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import traverse_plan
import traverse_window
from sustained_operator import rehearsal

rehearse = rehearsal(traverse_plan, traverse_window)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--deals', action='store_true')
    cli.add_argument('--slot', type=int, choices=(0, 1))
    cli.add_argument('--count', type=int, choices=range(1, 9), default=5)
    args = cli.parse_args()
    rehearse(args.exe, range(2) if args.slot is None else [args.slot], args.count, args.deals)
