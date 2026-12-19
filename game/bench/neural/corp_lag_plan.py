"""E423. Package the E367 transfer with E424 and a Corp-only rival schedule."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from horizon_spec import HORIZON
import lagged_plan as rotation
from queue_corp_lag import PAIRS, SIM, WORKER, WORKLOADS


TARGET = Path('.neural/cloud-corp-lag-e423')
BINARY = Path('.neural/linux-e424/trace7-sim')
EXE = '.neural/progress-e424'
MODULES = (*rotation.MODULES, 'corp_lag.py')
PAYLOAD = (*rotation.PAYLOAD[:2], 'queue_corp_lag.py', 'corp_lag_proof.py', *rotation.PAYLOAD[2:])
PLAN = 'db28c417b641ce18ed876ecfb26b5cd20b7befb4811bad352570950229595c31'
LAUNCH = '8eb3c333d2344ca899d5f61e51def59d80db48be8b0100ff382b25860bf0be75'
CORP = rotation.Rotation(TARGET, BINARY, EXE, SIM, WORKER, PAIRS, WORKLOADS,
                         '--corp-lag-order', MODULES, PAYLOAD, PLAN, LAUNCH)


def build(check=False):
    if check:
        return rotation.build(True, variant=CORP)
    from corp_lag import inject
    return rotation.build(variant=CORP, inject=inject)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--check', action='store_true')
    print(json.dumps(build(p.parse_args().check), indent=2))
