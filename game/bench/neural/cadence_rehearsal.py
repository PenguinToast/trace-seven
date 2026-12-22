"""E1304. Compare uninterrupted and resumed CPU pairs, including the order labels."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cadence_plan as plan
import queue_cadence
import sequence_rehearsal as first
from span_window import _bind


histories = _bind(first.histories, plan=plan, queue_sequence=queue_cadence)
rehearse = _bind(first.rehearse, plan=plan, queue_sequence=queue_cadence, histories=histories)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--slot', type=int, choices=(0, 1))
    args = cli.parse_args()
    rehearse(range(2) if args.slot is None else [args.slot])
