"""E1268. Bind Ascent to the unchanged two-pass E859 learner and E1147 actor."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ascent_parents as parents
import ascent_registration as schedules
import ascent_rule as rule
from ascent_rule import SEEDS, ROUNDS, MID, WORKLOADS, LANES, rate, checkpoint, digest, require
import queue_relay as prior
from queue_relay import PAST, PAST_SHA
from queue_span import queue
from span_window import _bind
import sustained_fork
import sweep_gate


EXE = '.neural/progress-e1147'
SIM = '85b3447f9f49ef01891d233492e1980c42bf79a7bea975b085b2dc45e4f70bd8'
FROZEN = 'bf28838196be8067ff2dcca674089bcc031e86332515e21ca65c46cc6765d33b'
STAGING = {'credit_stage.py': '278e582eb33edae05ec438848233bd842ccbc8098df35d517675222cf31e6927'}
REFEREE = {'native_audit.py': '89ac372c4f8cd4b17e52a252165e479b00224584d7822418bf434e8f5aa1c576'}
MODULES = (parents, schedules, rule, sustained_fork)
CROSSOVER = sweep_gate.Gate(tuple(SEEDS))


def _fixed():
    inherited = prior._fixed()
    del inherited['warm_rate.py']
    require(digest(parents.canonical(inherited)) == FROZEN, 'Changed frozen E859 learner')
    return inherited | REFEREE | STAGING | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n')) for m in MODULES}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(rule.binding(manifest))}


def harness(script, adapter, origins, gate, fixed):
    """Bind the E859 parent and child to one schedule, including prefix replay."""
    require(tuple(adapter.SEEDS) == gate.jobs and adapter.ROUNDS == prior.ROUNDS
            and adapter.MID == prior.MID, 'Changed course boundary')
    common = dict(SEEDS=adapter.SEEDS, rate=adapter.rate)
    paths = dict(checkpoint=adapter.checkpoint, rate=adapter.rate)
    job = _bind(prior.job, SEEDS=adapter.SEEDS, EXE=EXE)
    command = _bind(prior.command, checkpoint=adapter.checkpoint, **common)
    verify = _bind(prior.verify, **common)
    prefix = _bind(prior.prefix, WORKLOADS=adapter.WORKLOADS, checkpoint=adapter.checkpoint,
                   circuit_parents=origins, CROSSOVER=gate, verify=verify, **common)
    base = contextmanager(_bind(unwrap(prior._worker), _fixed=fixed, __file__=script, SEEDS=adapter.SEEDS,
                                EXE=EXE, SIM=SIM, WORKLOADS=adapter.WORKLOADS, verify=verify, prefix=prefix,
                                circuit_rule=adapter, command=command, _summary=_bind(prior._summary, **paths)))
    relay = contextmanager(_bind(unwrap(prior.worker), _worker=base))

    @contextmanager
    def worker(script, smoke):
        sweep_gate.check_libraries(queue.digest)
        with relay(script, smoke):
            yield

    child = _bind(prior.child, worker=worker, CROSSOVER=gate)
    main = _bind(prior.main, worker=worker, job=job)
    return job, command, verify, prefix, worker, child, main


job, command, verify, prefix, worker, child, main = harness(__file__, rule, parents, CROSSOVER, _fixed)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
