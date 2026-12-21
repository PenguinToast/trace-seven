"""E1174. Alternate dense and routed primary inference under the full training gate."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import route_gate
import route_parents as parents
import route_registration as schedules
import route_rule as rule
from route_rule import (SEEDS, ROUNDS, MID, WORKLOADS, TREATMENT, LANES, rate,
                      checkpoint, digest, require)
import queue_tempo as paired
from queue_tempo import PAST, PAST_SHA
from span_window import _bind


EXE = '.neural/progress-e1147'
SIM = '85b3447f9f49ef01891d233492e1980c42bf79a7bea975b085b2dc45e4f70bd8'
REFEREE = {'native_audit.py': '429993f19de62012af43073eb1ce9700ede464e96d6b44ea8b71c63c5cb9c685'}
# E1158 source is staged inside the sealed runtime. Import it only there.
ROUTING = {
    'routed_upload.py': '2bcdced46b6161c13172cba41d5931cc38257485ddf70c94aa71004461af94a6',
    'actor_route.py': 'd2efb7cb0e4a6b2026a7c4335514c7371ce23ffce9127df2e9c9790af4c1d4fe',
    'actor_graph.py': 'b7c3410f605bbf2bc1c4ef932ba116e9b0c073d54a58316383b8f19a025e088a',
    'actor_receive.py': 'd97a9e572a052706e9cec45f76265715c35d13a13bd7eecda30625bf413cb6e2',
    'actor_drift.py': '6ca634624a4fbe1e90e08effff33a4c991ae5b0854c4644b73f6e60a5cab41a0',
    'dual_report.py': 'b102a183d056335691033562fd6a9dd6987e852bbfa2ffb610aa66cc07a0ad94',}
MODULES = (*paired.MODULES, parents, schedules, rule)


def _fixed():
    return paired._fixed() | REFEREE | ROUTING | {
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
        require('route' in row, 'Missing route assignment')
        route_gate.verify(row['route'], self.jobs.index(job), i, smoke, slot=LANES.index(lane),
                          log=row['log'], upload=row['upload'])
        return dict(tag, route=row['route'])

    @contextmanager
    def install(self, folder, slot, queue):
        job = Path(queue.read(folder/'run.json')['commands'][slot][1]).parent.name
        with super().install(folder, slot, queue), route_gate.install(folder, slot, queue, self.jobs.index(job)):
            yield


CROSSOVER = Gate(tuple(SEEDS))
job = _bind(paired.job, SEEDS=SEEDS, EXE=EXE)
command = _bind(paired.command, SEEDS=SEEDS, rate=rate, checkpoint=checkpoint)
_summary = _bind(paired._summary, checkpoint=checkpoint, rate=rate)
_prefix = _bind(paired._prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, checkpoint=checkpoint, rate=rate,
                circuit_parents=parents, CROSSOVER=CROSSOVER, verify=verify)
_read_prefix = _bind(paired.prefix, _prefix=_prefix)


def prefix(adapter, lane, count, smoke):
    import json
    result = _read_prefix(adapter, lane, count, smoke)
    if count:
        proofs = [json.loads((lane/f'{i:04d}.ready.json').read_bytes())['route'] for i in range(count)]
        route_gate.verify_series(proofs, tuple(SEEDS).index(lane.parent.name), LANES.index(lane.name), smoke=smoke)
    return result


worker = contextmanager(_bind(unwrap(paired.worker), _fixed=_fixed, __file__=__file__, SEEDS=SEEDS,
                              WORKLOADS=WORKLOADS, TREATMENT=TREATMENT, job=job, prefix=prefix,
                              EXE=EXE, SIM=SIM, command=command, _summary=_summary, verify=verify))
child = _bind(paired.child, worker=worker, CROSSOVER=CROSSOVER)


def main(argv):
    import group_panels
    job(argv)
    # The inherited rate experiment paired action RNG as well as deals.
    # Here prefix() authenticates every lane's seed, workload and parent.
    # Require the same deals and distinct streams at the joint boundary.
    independent = paired._adapt(
        paired.warm.main,
        "trial.check_prefix(root/'lane0', root/'lane1', 1, identical_updates=False)",
        "require(SEEDS[name][0] != SEEDS[name][1] and "
        "queue.digest(root/'lane0-workload.json') == queue.digest(root/'lane1-workload.json') and "
        "queue.digest(root/'lane0'/'0000.choices.json') != queue.digest(root/'lane1'/'0000.choices.json'), "
        "'Expected matched route deals and independent opening actions')")
    with worker(Path(argv[0])), patch.object(paired.curve, 'evaluate', group_panels.evaluate):
        return independent(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
