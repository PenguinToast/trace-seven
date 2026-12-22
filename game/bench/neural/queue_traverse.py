"""E1343. Continue the four Summit optimizers on Traverse's audited registrations."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_relay as prior
from queue_relay import PAST, PAST_SHA
from queue_span import queue
from span_window import _bind
import traverse_parents as parents
import traverse_registration as schedules
import traverse_rule as rule
from traverse_rule import SEEDS, ROUNDS, MID, WORKLOADS, LANES, rate, checkpoint, digest, require
import sustained_fork
import sweep_gate


EXE = '.neural/progress-e1147'
SIM = '85b3447f9f49ef01891d233492e1980c42bf79a7bea975b085b2dc45e4f70bd8'
FROZEN = 'bf28838196be8067ff2dcca674089bcc031e86332515e21ca65c46cc6765d33b'
STAGING = {'credit_stage.py': '278e582eb33edae05ec438848233bd842ccbc8098df35d517675222cf31e6927'}
REFEREE = {'native_audit.py': 'fbbc250c5ae5e2651cefce20653b5877144c47932b32ca53d26b20fffd2f139a'}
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


# Bind directly to the signed E859 files. The isolated child has no Summit
# modules and must authenticate every restored marker against Traverse.
require(tuple(SEEDS) == CROSSOVER.jobs and (ROUNDS, MID) == (prior.ROUNDS, prior.MID),
        'Changed Traverse course boundary')
job = _bind(prior.job, SEEDS=SEEDS, EXE=EXE)
command = _bind(prior.command, checkpoint=checkpoint, SEEDS=SEEDS, rate=rate)
verify = _bind(prior.verify, SEEDS=SEEDS, rate=rate)
prefix = _bind(prior.prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, checkpoint=checkpoint, rate=rate,
               circuit_parents=parents, CROSSOVER=CROSSOVER, verify=verify)
_summary = _bind(prior._summary, checkpoint=checkpoint, rate=rate)
_worker = contextmanager(_bind(unwrap(prior._worker), _fixed=_fixed, __file__=__file__, SEEDS=SEEDS,
                               EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS, verify=verify, prefix=prefix,
                               circuit_rule=rule, command=command, _summary=_summary))
_relay = contextmanager(_bind(unwrap(prior.worker), _worker=_worker))


@contextmanager
def worker(script, smoke):
    sweep_gate.check_libraries(queue.digest)
    with _relay(script, smoke):
        yield


child = _bind(prior.child, worker=worker, CROSSOVER=CROSSOVER)
main = _bind(prior.main, worker=worker, job=job)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
