"""E1027. Compare the ordinary and cache builders on four E991 continuations.

Run cache_plan.py E991_ATTEMPT --preview --deals after the terminal
archives are verified. The independent E1010 pilot supplies only the
lease handoff. No pilot weights, moments or private targets enter here.
"""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cache_gate
import cache_parents as parents
import cache_dual_referee as referee
import cache_registration as registration
from cache_registration import REGISTRATIONS
import cache_rule as adapter
from checkpoint_window import regular
import cloud_queue
import credit_live_plan as previous
from index_replicates import fingerprint
from queue_cache_stage import MODULES, EXE, SIM, SEEDS, WORKLOADS, ROUNDS, MID, PAST, PAST_SHA, job, scripts
import relay_plan as source
from relay_plan import PREFIX, TABLE, REFERENCE, read_plan, members, digest, require
from span_window import _bind


TARGET = Path('.neural/cloud-cache-e1027')
BINARY = Path('.neural/linux-e1007/trace7-sim')
CACHED = Path('.neural/credit-cache-e1014/libcredit_stream.so')
WORKERS = (*source.WORKERS[:2], *cloud_queue.CACHE_STAGE_WORKERS, *source.WORKERS[2:])
PLAN = '7b0422c4fa7272275998d0625c196882c7ddea070ceb3cf8f914c5bcf0e4ded7'
LAUNCH = 'c2aa8ac1686813d482cfb0471ff572e9a5776afc8d898769f5b5eac568843bf4'

jobs = _bind(source.jobs, job=job, SEEDS=SEEDS, EXE=EXE)
paths = _bind(source.paths, SEEDS=SEEDS)

# Reuse E991's authenticated E859 source, fixed rival, parent checks,
# original E964 library and all its unmodified worker and referee checks.
_overlay = _bind(previous.overlay, parent_plan=previous, parents=parents, BINARY=BINARY, SIM=SIM, EXE=EXE,
                 paths=paths, scripts=scripts, registration=registration, adapter=adapter,
                 MODULES=MODULES, referee=referee)


def overlay(folder, manifest, blobs):
    base, files = _overlay(folder, manifest, blobs)
    path = cache_gate.CACHE_LIBRARY.as_posix()
    payload = regular(CACHED).read_bytes()
    require(path not in files and digest(payload) == cache_gate.CACHE_PIN, 'Changed cached builder')
    with (folder/path).open('xb') as f:
        f.write(payload)
    return base, files | {path: cache_gate.CACHE_PIN}


_read_course = _bind(source._read_course, TARGET=TARGET, jobs=jobs, SEEDS=SEEDS, WORKERS=WORKERS,
                     adapter=adapter, scripts=scripts, paths=paths, parents=parents, EXE=EXE, SIM=SIM,
                     registration=registration, REFERENCE=REFERENCE)
_read_inputs = _bind(source._read, _read_course=_read_course)


def check_sources(root):
    files = json.loads(regular(root/'files.json').read_bytes())
    referee.verify(files)
    cache_gate.check_libraries(lambda path: files.get(path.as_posix()))


def _read(root):
    result = _read_inputs(root)
    check_sources(root)
    return result


assemble = _bind(source.assemble, SEEDS=SEEDS, overlay=overlay, jobs=jobs, _read=_read)
_verify = _bind(source.verify, REFERENCE=REFERENCE, registration=registration, REGISTRATIONS=REGISTRATIONS,
                WORKLOADS=WORKLOADS, __name__=__name__)


def verify(root, dest, deals):
    check_sources(root)
    _verify(root, dest, deals)


def _sealed(root):
    result, course, pins = _read(root)
    require(parents.REPORT is not None and (result['plan'], result['launch']) == (PLAN, LAUNCH)
            and result['origins'] == adapter.PARENTS, 'Unverified E1027 package or E991 parents')
    return result, course, pins


def course(root):
    return _sealed(root)[1]


def script_pins(root):
    return _sealed(root)[2]


_build = _bind(source.build, TARGET=TARGET, parents=parents, assemble=assemble, _read=_read,
               _sealed=_sealed, verify=verify)


def build(attempt=None, check=False, deals=False, *, preview=False):
    require(check or attempt is not None, 'Expected both final E991 archives')
    return _build(attempt, check, deals, preview=preview)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    operation = cli.add_mutually_exclusive_group()
    operation.add_argument('--check', action='store_true')
    operation.add_argument('--preview', action='store_true')
    cli.add_argument('--deals', action='store_true')
    print(json.dumps(build(**vars(cli.parse_args()))))
