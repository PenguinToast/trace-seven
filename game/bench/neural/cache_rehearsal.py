"""E1027. Compare uninterrupted and restored CPU continuations for both GPUs.

Use -IB cache_rehearsal.py --deals --exe WINDOWS_ACTOR from the operator
game directory. E849 supplies only the CPU fixture weights. Replay the
E991 assignments and optimizer ages in isolated temporary packages.
"""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_plan as plan
import cache_rule
import cache_window
import circuit_rehearsal as prior
import credit_live_plan as parent
import credit_live_rehearsal as previous
import queue_cache_stage as worker
from span_window import _bind
import stride_rehearsal


fixture = _bind(stride_rehearsal.fixture, plan=plan, source_plan=parent)
pack = _bind(prior.pack, windows=cache_window)
resume = _bind(prior.resume, plan=plan, pack=pack, run=previous.run)
compare = _bind(prior.compare, circuit_gate=worker)
ages = _bind(previous.ages, credit_rule=cache_rule, worker=worker)
pair = _bind(previous.pair, plan=plan, credit_rule=cache_rule, pack=pack, resume=resume,
             compare=compare, ages=ages)
rehearse = _bind(previous.rehearse, plan=plan, credit_rule=cache_rule, fixture=fixture, pair=pair)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--deals', action='store_true')
    cli.add_argument('--slot', type=int, choices=(0, 1))
    cli.add_argument('--count', type=int, choices=range(1, 9), default=5)
    args = cli.parse_args()
    rehearse(args.exe, range(2) if args.slot is None else [args.slot], args.count, args.deals)
