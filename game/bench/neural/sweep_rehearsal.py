"""E1100. Replay the interrupted dual-lane course on CPU.

Use sweep_rehearsal.py --exe WINDOWS_ACTOR --deals from the operator.
Only E849 synthetic weights enter these two temporary workers.
"""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_plan as parent
import circuit_rehearsal as prior
import credit_live_rehearsal as previous
import queue_sweep as worker
from span_window import _bind
import stride_rehearsal
import sweep_plan as plan
import sweep_rule
import sweep_window


fixture = _bind(stride_rehearsal.fixture, plan=plan, source_plan=parent)
pack = _bind(prior.pack, windows=sweep_window)
resume = _bind(prior.resume, plan=plan, pack=pack, run=previous.run)
compare = _bind(prior.compare, circuit_gate=worker)
ages = _bind(previous.ages, credit_rule=sweep_rule, worker=worker)
pair = _bind(previous.pair, plan=plan, credit_rule=sweep_rule, pack=pack, resume=resume,
             compare=compare, ages=ages)
rehearse = _bind(previous.rehearse, plan=plan, credit_rule=sweep_rule, fixture=fixture, pair=pair)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--deals', action='store_true')
    cli.add_argument('--slot', type=int, choices=(0, 1))
    cli.add_argument('--count', type=int, choices=range(1, 9), default=5)
    args = cli.parse_args()
    rehearse(args.exe, range(2) if args.slot is None else [args.slot], args.count, args.deals)
