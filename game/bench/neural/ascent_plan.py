"""E1268. Continue the four E1239 endpoints with unchanged learning recipes.

Use ascent_plan.py E1239_ATTEMPT --preview --deals before sealing.
Preserve the E1147 simulator, two passes, four optimizer histories,
lane-specific rates and independent TypeScript verification.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reach_plan as predecessor
import cloud_queue
import sustained_operator
import queue_ascent as worker
from index_replicates import fingerprint
from queue_ascent import MODULES, EXE, SIM, SEEDS, WORKLOADS, ROUNDS, MID, PAST, PAST_SHA, job, scripts
import relay_plan as source
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
import ascent_parents as parents
import ascent_referee as referee
import ascent_registration as registration
from ascent_registration import REGISTRATIONS
import ascent_rule as adapter


TARGET = Path('.neural/cloud-ascent-e1268')
BINARY = Path('.neural/linux-e1147/trace7-sim')
WORKERS = (*source.WORKERS[:2], *cloud_queue.ASCENT_WORKERS, *source.WORKERS[2:])
PLAN = '14d6a07ec338ef7798e430426bcfb5a35df0ce7b9135185a4ea07f06352f5ba2'
LAUNCH = 'f82969f57967407c186b6d6809e428c7f4860f78465589427fd61658aef609a6'


api = sustained_operator.assembly(sys.modules[__name__])
jobs, paths, assemble, verify = api.jobs, api.paths, api.assemble, api.verify
_sealed, build, course, script_pins = api.sealed, api.build, api.course, api.script_pins


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
