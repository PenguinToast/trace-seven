"""CPU restart check using E1047's sealed parents with 2 deals per update.

Run context_rehearsal.py --exe .neural/listener-e869/debug/trace7-sim.exe
from the operator game directory. R2 and the rental are never accessed.
"""
import argparse
from hashlib import file_digest
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import context_plan as plan
from forecast_rehearsal import pair, workers
import queue_context

PIN = '9117b6ac0b308e54e1adbb1a4eedc527e7cfd9f7ed06d0200621e59ac84a7e47'


def rehearse(exe, slots):
    with plan.regular(exe).open('rb') as f:
        plan.require(file_digest(f, 'sha256').hexdigest() == PIN, 'Changed Windows actor')
    sealed, course, _ = plan._sealed(plan.TARGET)
    frozen = workers(plan.TARGET, sealed['launch'])
    for slot in slots:
        with TemporaryDirectory(dir=Path('.neural').resolve()) as folder:
            pair(plan, course, plan.TARGET, Path(folder), exe.absolute(), slot, frozen, 5, worker=queue_context)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--slot', type=int, choices=(0, 1))
    args = cli.parse_args()
    rehearse(args.exe, range(2) if args.slot is None else [args.slot])
