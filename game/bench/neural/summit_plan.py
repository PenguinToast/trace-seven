"""E1293. Continue the four E1268 endpoints with unchanged learning recipes.

Use summit_plan.py E1268_ATTEMPT --preview --deals before sealing.
Preserve the E1147 simulator, two passes, four optimizer histories,
lane-specific rates and independent TypeScript verification.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ascent_plan as predecessor
import cloud_queue
import sustained_operator
import queue_summit as worker
from index_replicates import fingerprint
from queue_summit import MODULES, EXE, SIM, SEEDS, WORKLOADS, ROUNDS, MID, PAST, PAST_SHA, job, scripts
import relay_plan as source
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
import summit_parents as parents
import summit_referee as referee
import summit_registration as registration
from summit_registration import REGISTRATIONS
import summit_rule as adapter


TARGET = Path('.neural/cloud-summit-e1293')
BINARY = Path('.neural/linux-e1147/trace7-sim')
WORKERS = (*source.WORKERS[:2], *cloud_queue.SUMMIT_WORKERS, *source.WORKERS[2:])
PLAN = 'bdd86607aaf68130d2de59c778256d873f76561d964306469fea89de0d709ee5'
LAUNCH = '4704bad44aa339cd8378109c818bc408f0a6d22121f69edcf30cbfda50c5d1c9'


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
