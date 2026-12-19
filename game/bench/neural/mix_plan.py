"""Build E465 from E428 with the E459 simulator. Run from game/ with Bun available."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import actor_mix as CREDIT
import credit_plan
import ordered_curve_plan as prior
from queue_mix import EXE, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job
import tail_plan


TARGET = Path('.neural/cloud-mix-e465')
BINARY = tail_plan.BINARY
REGISTRATIONS = prior.REGISTRATIONS
WORKERS = (*tail_plan.WORKERS[:2], 'queue_mix.py', *tail_plan.WORKERS[2:])
PLAN = '16c422e09997caca127c10da0e0916b3799fc295c23cfc7e678ce9eecabbe5d7'
LAUNCH = 'cae7a9ad2887804a5a6cb743c256f40e577ed9962a293fa416827c32a56d4978'
REFERENCE = '698ad555af199670d8ee2db9e176ee77374b3a2869ba9483a732ec9d041cd1e3'
EXPECTED = [('mix-a', (659, 659)), ('mix-b', (661, 661))]


def build(check=False):
    return credit_plan.build(sys.modules[__name__], check)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--check', action='store_true')
    print(json.dumps(build(p.parse_args().check), indent=2))
