"""E1304. Replicate Sequence on two fresh pairs without changing the learner."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cadence_parents as parents
import cadence_registration as schedules
import cadence_rule as rule
from cadence_rule import (LANES, MID, ROUNDS, SEEDS, SMOKE, TREATMENT, WORKLOADS, checkpoint,
                          digest, rate, require, verify)
import queue_sequence as first
from queue_sequence import EXE, EXTRA, OVERLAY, PAST, PAST_SHA, SIM, match_opening, queue
from span_window import _bind


REFEREE = {'native_audit.py': 'dc9e330f2f69b0c58d5239c0efde6b64ca25c023657a407f0f435bb0f51b7601'}
MODULES = (*first.MODULES, parents, schedules, rule)


def _fixed():
    return first._fixed() | REFEREE | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n'))
        for m in (parents, schedules, rule)}


scripts = _bind(first.scripts, _fixed=_fixed, rule=rule)
mode = _bind(first.mode, TREATMENT=TREATMENT)


class Gate(first.Gate):
    verify_marker = _bind(first.Gate.verify_marker, SEEDS=SEEDS, SMOKE=SMOKE, WORKLOADS=WORKLOADS,
                          mode=mode, verify=verify, ROUNDS=ROUNDS)


CROSSOVER = Gate(tuple(SEEDS))
job = _bind(first.job, SEEDS=SEEDS, EXE=EXE)
command = _bind(first.command, SEEDS=SEEDS, rate=rate, checkpoint=checkpoint)
_summary = _bind(first._summary, checkpoint=checkpoint, rate=rate)
prefix = _bind(first.prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, SMOKE=SMOKE, mode=mode,
               checkpoint=checkpoint, rate=rate, CROSSOVER=CROSSOVER)
worker = contextmanager(_bind(unwrap(first.worker), _fixed=_fixed, __file__=__file__, SEEDS=SEEDS,
                              WORKLOADS=WORKLOADS, TREATMENT=TREATMENT, job=job, prefix=prefix,
                              EXE=EXE, SIM=SIM, command=command, _summary=_summary, verify=verify))
child = _bind(first.child, worker=worker, CROSSOVER=CROSSOVER)
main = _bind(first.main, worker=worker, job=job)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
