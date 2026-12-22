"""E1351. Test Runner opening credit through both passes of paired self-play."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import outlook_gate
import outlook_registration as schedules
import outlook_rule as rule
from outlook_rule import (SEEDS, ROUNDS, MID, WORKLOADS, TREATMENT, LANES, rate,
                      checkpoint, digest, require)
import queue_tempo as paired
from queue_tempo import PAST, PAST_SHA
from span_window import _bind


EXE = '.neural/progress-e1147'
SIM = '85b3447f9f49ef01891d233492e1980c42bf79a7bea975b085b2dc45e4f70bd8'
REFEREE = {'native_audit.py': 'f80883a2518e7885f055caf28111dfda76a4f562b3005d26dbf3cfff9d02c596'}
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
    def inputs(proof):
        return {k: v for k, v in proof.items() if k not in ('slot', 'enabled', 'changed', 'applied_sha256')}

    require(left['iteration'] == right['iteration'] == 0 and (left['slot'], right['slot']) == (0, 1)
            and left['enabled'] is not right['enabled'] and inputs(left) == inputs(right)
            and all(p['applied_sha256'] == p['blend_sha256' if p['enabled'] else 'live_sha256']
                    and (p['changed'] > 0) == p['enabled'] for p in (left, right)),
            'Unmatched first Outlook credit or training histories')


class Gate(paired.Gate):
    base = _bind(paired.Gate.verify_marker, tempo_parents=rule, SEEDS=SEEDS,
                 WORKLOADS=WORKLOADS, rate=rate)

    def verify_marker(self, row, job, lane, i, *, smoke=False):
        tag = self.base(row, job, lane, i, smoke=smoke)
        require('outlook' in row and not ({'age', 'placement', 'stitch', 'unroll'} & row.keys()), 'Missing or mixed Outlook assignment')
        outlook_gate.verify(row['outlook'], self.jobs.index(job), i, smoke, slot=LANES.index(lane), log=row['log'])
        expected = (schedules.SMOKE if smoke else WORKLOADS)[job+'-0']
        require(row['identity']['workload'] == expected, 'Changed Outlook assignments')
        return dict(tag, outlook=row['outlook'])

    @contextmanager
    def install(self, folder, slot, queue):
        job = Path(queue.read(folder/'run.json')['commands'][slot][1]).parent.name
        with super().install(folder, slot, queue), outlook_gate.install(folder, slot, queue, self.jobs.index(job)):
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
