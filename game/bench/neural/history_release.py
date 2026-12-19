"""E417. Run the E413 comparison with physical card tracking in E414.

From game/ run python -B bench/neural/history_release.py [--check].
Keep the E413 package reproducible and never launch both for the same seeds.
"""
import argparse
import json
from pathlib import Path

import structured_plan as original
from structured_plan import REFERENCE, REGISTRATIONS, ROUNDS, SEEDS, WORKLOADS


TARGET = Path('.neural/cloud-history-e417')
BINARY = Path('.neural/linux-e414/trace7-sim')
EXE = '.neural/progress-e414'
SIM = '9522631c25e60726fbb6f8503244036fe5e7becdbf854ffa4fdae8422c5f9bc5'
PLAN = '8bb7e6e388fc75980e7de2db50e301c3860848cac6340b99c000befb7c693040'
LAUNCH = '3cfabefb2bd7288ac80ae40c1af17f54fcdefb9146baa599afb96654419237f8'


def build(check=False):
    release = original.Release(TARGET, BINARY, EXE, SIM, PLAN, LAUNCH)
    return original.build(check, release=release)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
