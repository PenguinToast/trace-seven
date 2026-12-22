"""E1276. Matched Runner order head on the two lower-rate Reach endpoints.

Use sequence_plan.py REACH_ATTEMPT --preview --deals in operator game/.
"""
import argparse
import json
from pathlib import Path
import sys
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular
from index_replicates import fingerprint
import cloud_queue
import sequence_overlay
import sequence_parents as parents
import sequence_referee as referee
import sequence_registration as registration
from sequence_registration import REGISTRATIONS
import sequence_rule as adapter
from queue_sequence import (EXE, SIM, REFEREE, PAST, PAST_SHA, MODULES, EXTRA, OVERLAY, SEEDS, LANES,
                            TREATMENT, WORKLOADS, ROUNDS, MID, job, scripts)
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import tempo_plan as paired


TARGET = Path('.neural/cloud-sequence-e1276')
BINARY = Path('.neural/linux-e1147/trace7-sim')
WORKERS = (*paired.source.WORKERS[:2], *cloud_queue.SEQUENCE_WORKERS, *paired.source.WORKERS[2:])
PLAN = '2f7a10a11bb0ed188fc03529f852e6c47e5713e846d30f3f953b10431c2f72b4'
LAUNCH = '9da57d5eaa85e3ca08bbaa79bab2c76b79bdef7efeeb26545f834cc5da3f74c0'

require(REFEREE == referee.SCRIPTS, 'Sequence referee mismatch')


def stage(folder, expected):
    """Apply the private verifier and checked order head to the disposable copy only."""
    result = referee.stage(folder, expected)
    original = sequence_overlay.future_overlay.ORIGINAL
    require(OVERLAY.keys() == original.keys(), 'Missing PPO changes')
    for name, pin in OVERLAY.items():
        key = PREFIX+name
        path = regular(folder/key)
        require(result[key] == original[name], 'Wrong original learner')
        data = sequence_overlay.render(name, path.read_bytes())
        require(digest(data) == pin, 'Changed order learner '+name)
        path.write_bytes(data)
        result[key] = pin
    return result


# Ship training-only dependencies without importing torch on the trusted operator.
learner = (*MODULES, *(SimpleNamespace(__file__=HERE/file) for file in EXTRA))
paths = _bind(paired.paths, SEEDS=SEEDS)
jobs = _bind(paired.jobs, paths=paths, job=job, EXE=EXE)
overlay = _bind(paired.overlay, parents=parents, referee=SimpleNamespace(stage=stage), MODULES=learner,
                EXE=EXE, SIM=SIM, BINARY=BINARY, registration=registration,
                adapter=adapter, paths=paths, scripts=scripts)
_read_course = _bind(paired._read_course, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE, SIM=SIM,
                     registration=registration)
_read = _bind(paired._read, _read_course=_read_course, referee=referee)


def _sealed(root):
    result, course, pins = _read(root)
    require(PLAN and LAUNCH and (result['plan'], result['launch']) == (PLAN, LAUNCH)
            and result['origins'] == adapter.PARENTS, 'Unsealed Sequence package')
    return result, course, pins


course = _bind(paired.course, _sealed=_sealed)
script_pins = _bind(paired.script_pins, _sealed=_sealed)
verify = _bind(paired.verify, SEEDS=SEEDS, ROUNDS=ROUNDS, WORKLOADS=WORKLOADS,
               registration=registration, __name__=__name__)
assemble = _bind(paired.assemble, SEEDS=SEEDS, overlay=overlay, jobs=jobs, _read=_read)
build = _bind(paired.build, TARGET=TARGET, parents=parents, assemble=assemble, _read=_read,
              _sealed=_sealed, verify=verify)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
