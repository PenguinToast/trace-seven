"""Build E513 from E428 with the E511 simulator. Run from game/ with Bun available."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import runner_trace as CREDIT
import credit_plan
import ordered_curve_plan as prior
from queue_trace import EXE, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job
import tail_plan


TARGET = Path('.neural/cloud-trace-e513')
BINARY = Path('.neural/linux-e511/trace7-sim')
REGISTRATIONS = prior.REGISTRATIONS
WORKERS = (*tail_plan.WORKERS[:2], 'queue_trace.py', *tail_plan.WORKERS[2:])
PLAN = '78f85cd3ec2d9547f37998f5ce43fcae9981b91c2b6625923dd322fe565c6049'
LAUNCH = 'e1220c5c1fd0bcbe11dfe03625f0f66644301b2b2345c54332a160183ce5884f'
REFERENCE = '698ad555af199670d8ee2db9e176ee77374b3a2869ba9483a732ec9d041cd1e3'
EXPECTED = [('trace-a', (719, 719)), ('trace-b', (727, 727))]


def build(check=False):
    return credit_plan.build(sys.modules[__name__], check)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--check', action='store_true')
    print(json.dumps(build(p.parse_args().check), indent=2))
