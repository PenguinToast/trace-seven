"""E1259. Test Runner recurrent boundaries using both passes of paired self-play."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stitch_gate
import stitch_parents as parents
import stitch_registration as schedules
import stitch_rule as rule
from stitch_rule import (SEEDS, ROUNDS, MID, WORKLOADS, TREATMENT, LANES, rate,
                      checkpoint, digest, require)
import queue_tempo as paired
from queue_tempo import PAST, PAST_SHA
from span_window import _bind


EXE = '.neural/progress-e1147'
SIM = '85b3447f9f49ef01891d233492e1980c42bf79a7bea975b085b2dc45e4f70bd8'
REFEREE = {'native_audit.py': '9f7e6dd09918641843cee46d251d2527d9d92e2cf6f500c7a63de658039fd675'}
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


def match_opening(left, right):
    # Both arms have the same 16-row blocks, ordering, batch shapes and
    # hypothetical boundary counts. Only the active cut count can differ.
    def paired(proof):
        return dict({k: v for k, v in proof.items() if k not in ('slot', 'enabled', 'passes')},
                    passes=[{k: v for k, v in step.items() if k != 'cuts'} for step in proof['passes']])

    require(left['iteration'] == right['iteration'] == 0 and (left['slot'], right['slot']) == (0, 1)
            and left['enabled'] is not right['enabled'] and len(left['passes']) == len(right['passes']) == 2
            and paired(left) == paired(right), 'Unmatched first Stitch training histories')


class Gate(paired.Gate):
    base = _bind(paired.Gate.verify_marker, tempo_parents=parents, SEEDS=SEEDS,
                 WORKLOADS=WORKLOADS, rate=rate)

    def verify_marker(self, row, job, lane, i, *, smoke=False):
        tag = self.base(row, job, lane, i, smoke=smoke)
        require('stitch' in row and not ({'age', 'placement'} & row.keys()), 'Missing or mixed Stitch assignment')
        stitch_gate.verify(row['stitch'], self.jobs.index(job), i, smoke, slot=LANES.index(lane), log=row['log'])
        return dict(tag, stitch=row['stitch'])

    @contextmanager
    def install(self, folder, slot, queue):
        job = Path(queue.read(folder/'run.json')['commands'][slot][1]).parent.name
        with super().install(folder, slot, queue), stitch_gate.install(folder, slot, queue, self.jobs.index(job)):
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
