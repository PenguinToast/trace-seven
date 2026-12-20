"""E565. Vary only the pre-action Runner baseline in matched late Scratch forks."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import phase_weight_plan as paired
from phase_weight_plan import REFERENCE, REGISTRATIONS, source
from queue_baseline import EXE, PARENTS, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job
import runner_baseline as adapter


TARGET = Path('.neural/cloud-baseline-e565')
WORKERS = tuple('queue_baseline.py' if name == 'queue_phase.py' else name for name in paired.WORKERS)
FIELD, ENABLED, LABEL = 'baseline_adjustment', 'lagged', 'baseline'
PLAN = '54e0d2e279b7f7ee43cd700a875facf78a5c89b230e846dc3f7eb58bf7426331'
LAUNCH = '2e52532b6f554f2c437d03060fb8e8406113d85893e5f5908713f0f97c381ef2'


def jobs():
    return paired.jobs(sys.modules[__name__])


def overlay(folder):
    return paired.overlay(folder, sys.modules[__name__])


def build(check=False):
    return source.build(check, study=sys.modules[__name__])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check)))
