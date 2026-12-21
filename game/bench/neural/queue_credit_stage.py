"""E991. Continue four E900 optimizers with E966 host staging as the only crossover."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import credit_gate
import credit_live_registration as credit_registration
import credit_parents
import credit_rule
from credit_rule import SEEDS, ROUNDS, MID, WORKLOADS, LANES, rate, checkpoint, digest, require
import queue_relay as prior
from queue_relay import PAST, PAST_SHA
from queue_span import queue
from span_window import _bind
import sustained_fork


EXE = '.neural/progress-e979'
SIM = 'bf19e245303c1623d1e8f5353ee16790c75f6414e307941f79e673179b1fb302'
CROSSOVER = credit_gate.Gate(tuple(SEEDS))
FROZEN = 'bf28838196be8067ff2dcca674089bcc031e86332515e21ca65c46cc6765d33b'
REFEREE = {'native_audit.py': '4612bd6624eeb4dd88a9547179d9f1c2631118f41c2450dbf56b34d9dbae9a69'}
# credit_stage imports the sealed learner's resident format. Load it only
# in the child after the overlay and its dependencies have been verified.
STAGING = {'credit_stage.py': '278e582eb33edae05ec438848233bd842ccbc8098df35d517675222cf31e6927'}
MODULES = (credit_parents, credit_registration, credit_rule, sustained_fork)


def _fixed():
    inherited = prior._fixed()
    del inherited['warm_rate.py']
    require(digest(credit_parents.canonical(inherited)) == FROZEN, 'Changed frozen E859 learner')
    return inherited | REFEREE | STAGING | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n')) for m in MODULES}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(credit_rule.binding(manifest))}


# Keep the two-pass learner and sparse recovery. Every old marker must
# prove the same direct referee and the staging assignment at its cursor.
job = _bind(prior.job, SEEDS=SEEDS, EXE=EXE)
command = _bind(prior.command, checkpoint=checkpoint, SEEDS=SEEDS, rate=rate)
verify = _bind(prior.verify, SEEDS=SEEDS, rate=rate)
prefix = _bind(prior.prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, checkpoint=checkpoint, rate=rate,
               circuit_parents=credit_parents, CROSSOVER=CROSSOVER, verify=verify)
_summary = _bind(prior._summary, checkpoint=checkpoint, rate=rate)
_worker = contextmanager(_bind(unwrap(prior._worker), _fixed=_fixed, __file__=__file__, SEEDS=SEEDS,
                               EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS, verify=verify, prefix=prefix,
                               circuit_rule=credit_rule, command=command, _summary=_summary))
_relay = contextmanager(_bind(unwrap(prior.worker), _worker=_worker))


@contextmanager
def worker(script, smoke):
    require(queue.digest(credit_gate.LIBRARY) == credit_gate.PIN, 'Changed credit staging library')
    with _relay(script, smoke):
        yield


child = _bind(prior.child, worker=worker, CROSSOVER=CROSSOVER)
main = _bind(prior.main, worker=worker, job=job)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
