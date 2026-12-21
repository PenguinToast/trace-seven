"""E1115. Change only the weight on voluntary Runner advantages."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import age_gate
import age_parents as parents
import age_registration as schedules
import age_rule as rule
from age_rule import (SEEDS, ROUNDS, MID, WORKLOADS, TREATMENT, LANES, rate,
                      checkpoint, digest, require)
import queue_tempo as paired
from queue_tempo import PAST, PAST_SHA
from span_window import _bind


EXE = '.neural/progress-e1054'
SIM = '975dd251439f969875f28c0cd0c9aa8a2d095c8f021de9b83a1b3177de15679a'
REFEREE = {'native_audit.py': 'ed754b6bf50fadb4893f10291f7ad89c7aaf9d3e9ee645793584245f016ca49b'}
MODULES = (*paired.MODULES, parents, schedules, rule)


def _fixed():
    return paired._fixed() | REFEREE | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n'))
        for m in (parents, schedules, rule)}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(rule.binding(manifest))}


def verify(log):
    import stream_epoch
    return stream_epoch.verify(log)


class Gate(paired.Gate):
    base = _bind(paired.Gate.verify_marker, tempo_parents=parents, SEEDS=SEEDS,
                 WORKLOADS=WORKLOADS, rate=rate)

    def verify_marker(self, row, job, lane, i, *, smoke=False):
        tag = self.base(row, job, lane, i, smoke=smoke)
        require('age' in row, 'Missing age assignment')
        age_gate.verify(row['age'], self.jobs.index(job), i, smoke, slot=LANES.index(lane), log=row['log'])
        return dict(tag, age=row['age'])

    @contextmanager
    def install(self, folder, slot, queue):
        job = Path(queue.read(folder/'run.json')['commands'][slot][1]).parent.name
        with super().install(folder, slot, queue), age_gate.install(folder, slot, queue, self.jobs.index(job)):
            yield


CROSSOVER = Gate(tuple(SEEDS))
job = _bind(paired.job, SEEDS=SEEDS, EXE=EXE)
command = _bind(paired.command, SEEDS=SEEDS, rate=rate, checkpoint=checkpoint)
_summary = _bind(paired._summary, checkpoint=checkpoint, rate=rate)
_prefix = _bind(paired._prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, checkpoint=checkpoint, rate=rate,
                circuit_parents=parents, CROSSOVER=CROSSOVER, verify=verify)
prefix = _bind(paired.prefix, _prefix=_prefix)
worker = contextmanager(_bind(unwrap(paired.worker), _fixed=_fixed, __file__=__file__, SEEDS=SEEDS,
                              WORKLOADS=WORKLOADS, TREATMENT=TREATMENT, job=job, prefix=prefix,
                              EXE=EXE, SIM=SIM, command=command, _summary=_summary, verify=verify))
child = _bind(paired.child, worker=worker, CROSSOVER=CROSSOVER)
main = _bind(paired.main, worker=worker, job=job)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
