"""E1010. Assemble or verify the matched historical replay experiment.

From the operator game directory use anchor_plan.py STRIDE_ATTEMPT
--preview --deals. Pin the verified preview before publishing any package.
"""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular
from index_replicates import fingerprint
import cloud_queue
import anchor_overlay
import anchor_parents as parents
import anchor_referee
import anchor_registration as registration
from anchor_registration import REGISTRATIONS
import anchor_rule as adapter
from queue_anchor import (EXE, SIM, PAST, PAST_SHA, MODULES, EXTRA, SEEDS, LANES, TREATMENT,
                          WORKLOADS, ROUNDS, MID, job, scripts)
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind
import tempo_plan as paired


TARGET = Path('.neural/cloud-anchor-e1010')
BINARY = Path('.neural/linux-e1007/trace7-sim')
WORKERS = (*paired.source.WORKERS[:2], *cloud_queue.ANCHOR_WORKERS, *paired.source.WORKERS[2:])
PLAN = '30e682ae4c21761594671c0465a2cb83f5b9c607ad5329b8ea7b64a506b1c598'
LAUNCH = '0790e8ec436afc9bd75ec4ffb2d47aaa5bb216b8c0aab67d7336c2a881742e25'

paths = _bind(paired.paths, SEEDS=SEEDS)
jobs = _bind(paired.jobs, paths=paths, job=job, EXE=EXE)


class Overlay:
    @staticmethod
    def stage(folder, files):
        expected = anchor_referee.stage(folder, files)
        work = PREFIX+'native.py'
        raw = anchor_overlay.source(regular(folder/work).read_bytes(),
                                    regular(folder/PREFIX/'arena.py').read_bytes())
        require(digest(raw) == parents.WORKER, 'Changed signed replay builder')
        (folder/work).write_bytes(raw)
        expected[work] = parents.WORKER
        for name in EXTRA:
            path = folder/PREFIX/name
            data = regular(HERE/name).read_bytes().replace(b'\r\n', b'\n')
            compile(data, name, 'exec')
            with path.open('xb') as f:
                f.write(data)
            expected[PREFIX+name] = digest(data)
        return expected

    verify = staticmethod(anchor_referee.verify)


overlay = _bind(paired.overlay, parents=parents, referee=Overlay, MODULES=MODULES,
                EXE=EXE, SIM=SIM, BINARY=BINARY, registration=registration,
                adapter=adapter, paths=paths, scripts=scripts)
_read_course = _bind(paired._read_course, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE, SIM=SIM,
                     registration=registration)
_read = _bind(paired._read, _read_course=_read_course, referee=anchor_referee)


def _sealed(root):
    import stride_plan
    result, course, pins = _read(root)
    doc = json.loads((root/'origins.json').read_bytes())
    require(PLAN and LAUNCH and (result['plan'], result['launch']) == (PLAN, LAUNCH)
            and result['origins'] == adapter.PARENTS
            and (doc['plan'], doc['launch']) == (stride_plan.PLAN, stride_plan.LAUNCH),
            'Unsealed historical study or wrong initial optimizers')
    return result, course, pins


course = _bind(paired.course, _sealed=_sealed)
script_pins = _bind(paired.script_pins, _sealed=_sealed)
verify = _bind(paired.verify, SEEDS=SEEDS, WORKLOADS=WORKLOADS, registration=registration, __name__=__name__)
assemble = _bind(paired.assemble, SEEDS=SEEDS, overlay=overlay, jobs=jobs, _read=_read)
build = _bind(paired.build, TARGET=TARGET, parents=parents, assemble=assemble, _read=_read,
              _sealed=_sealed, verify=verify)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
