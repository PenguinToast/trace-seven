"""E1505. Continue the four Advance optimizers on Voyage's audited registrations."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_relay as prior
from queue_relay import PAST, PAST_SHA
from queue_span import queue
from span_window import _bind
import voyage_parents as parents
import voyage_registration as schedules
import voyage_rule as rule
from voyage_rule import SEEDS, ROUNDS, MID, WORKLOADS, LANES, rate, checkpoint, digest, require
import sustained_fork
import sweep_gate


EXE = '.neural/progress-e1505'
SIM = '564180e43382d8bd84a043d7d62341254457536536241e9241d10613e9a309f2'
FROZEN = 'bf28838196be8067ff2dcca674089bcc031e86332515e21ca65c46cc6765d33b'
STAGING = {'credit_stage.py': '278e582eb33edae05ec438848233bd842ccbc8098df35d517675222cf31e6927'}
REFEREE = {'native_audit.py': 'c84480eb1714d95a5e0926e9f0e4d1c27ded60ae97ac5eb73025353a7535e4b7'}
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


# Bind directly to the signed E859 files. The isolated child has no Advance
# modules and must authenticate every restored marker against Voyage.
require(tuple(SEEDS) == CROSSOVER.jobs and (ROUNDS, MID) == (prior.ROUNDS, prior.MID),
        'Changed Voyage course boundary')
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
