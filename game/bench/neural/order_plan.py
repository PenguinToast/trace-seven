"""Build E521 from E428 with the E518 simulator. Run from game/ with Bun available."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import order_overlay as CREDIT
import credit_plan
import ordered_curve_plan as prior
from queue_order import EXE, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job
import tail_plan


TARGET = Path('.neural/cloud-order-e521')
BINARY = Path('.neural/linux-e518/trace7-sim')
REGISTRATIONS = prior.REGISTRATIONS
WORKERS = (*tail_plan.WORKERS[:2], 'queue_order.py', *tail_plan.WORKERS[2:])
PATCH = 'learning.py'
EXTRAS = ('seat_order.py',)
PLAN = '8019ae252ae9b12d7ffb3cc09d0f5fa45b0d2a84bd9c321d3fc6d793613731f8'
LAUNCH = '4fed1a297b181b3cd879b063a176175327209bae310d92c6a47421acf94bac0b'
REFERENCE = '698ad555af199670d8ee2db9e176ee77374b3a2869ba9483a732ec9d041cd1e3'
EXPECTED = [('order-a', (733, 733)), ('order-b', (739, 739))]


def build(check=False):
    return credit_plan.build(sys.modules[__name__], check)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--check', action='store_true')
    print(json.dumps(build(p.parse_args().check), indent=2))
