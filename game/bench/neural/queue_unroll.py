"""E1278. Test Runner recurrent boundaries using both passes of paired self-play."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import unroll_gate
import unroll_registration as schedules
import unroll_rule as rule
from unroll_rule import (SEEDS, ROUNDS, MID, WORKLOADS, TREATMENT, LANES, rate,
                      checkpoint, digest, require)
import queue_tempo as paired
from queue_tempo import PAST, PAST_SHA
from span_window import _bind


EXE = '.neural/progress-e1147'
SIM = '85b3447f9f49ef01891d233492e1980c42bf79a7bea975b085b2dc45e4f70bd8'
REFEREE = {'native_audit.py': 'b3659280b2e1dd5b7350df9c0a26c5bc32972603311b0d09112f04c5b36df089'}
MODULES = (*paired.MODULES, schedules, rule)


def _fixed():
    return paired._fixed() | REFEREE | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n'))
        for m in (schedules, rule)}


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
            and paired(left) == paired(right), 'Unmatched first Unroll training histories')


class Gate(paired.Gate):
    base = _bind(paired.Gate.verify_marker, tempo_parents=rule, SEEDS=SEEDS,
                 WORKLOADS=WORKLOADS, rate=rate)

    def verify_marker(self, row, job, lane, i, *, smoke=False):
        tag = self.base(row, job, lane, i, smoke=smoke)
        require('unroll' in row and not ({'age', 'placement', 'stitch'} & row.keys()), 'Missing or mixed Unroll assignment')
        unroll_gate.verify(row['unroll'], self.jobs.index(job), i, smoke, slot=LANES.index(lane), log=row['log'])
        expected = (schedules.SMOKE if smoke else WORKLOADS)[job+'-0']
        require(row['identity']['workload'] == expected, 'Changed Unroll assignments')
        return dict(tag, unroll=row['unroll'])

    @contextmanager
    def install(self, folder, slot, queue):
        job = Path(queue.read(folder/'run.json')['commands'][slot][1]).parent.name
        with super().install(folder, slot, queue), unroll_gate.install(folder, slot, queue, self.jobs.index(job)):
            yield


CROSSOVER = Gate(tuple(SEEDS))
job = _bind(paired.job, SEEDS=SEEDS, EXE=EXE)
command = _bind(paired.command, SEEDS=SEEDS, rate=rate, checkpoint=checkpoint)
_summary = _bind(paired._summary, checkpoint=checkpoint, rate=rate)
_prefix = _bind(paired._prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, checkpoint=checkpoint, rate=rate,
                circuit_parents=rule, CROSSOVER=CROSSOVER, verify=verify)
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
