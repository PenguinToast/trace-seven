"""E1115. Compare both five-marker resumes with their uninterrupted CPU trials."""
import argparse
from hashlib import file_digest
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular
from forecast_rehearsal import pair, workers
import age_plan as plan
import queue_age


def rehearse(slots):
    exe = regular(Path('.neural/actor-e1054.exe')).resolve(strict=True)
    with exe.open('rb') as f:
        plan.require(file_digest(f, 'sha256').hexdigest() ==
                     '1aa65ed990c7126c707e2cdb174a8303e4ec1f2750ba43155943eb7aade80980', 'Changed Windows actor')
    sealed, course, _ = plan._sealed(plan.TARGET)
    frozen = workers(plan.TARGET, sealed['launch'])
    for slot in slots:
        with TemporaryDirectory(dir=Path('.neural').resolve()) as folder:
            pair(plan, course, plan.TARGET, Path(folder), exe, slot, frozen, 5, worker=queue_age)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--slot', type=int, choices=(0, 1))
    args = cli.parse_args()
    rehearse(range(2) if args.slot is None else [args.slot])
