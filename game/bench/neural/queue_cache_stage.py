"""E1027. Compare E991 and E1014 staging on the same verified Scratch recipe."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_gate
import cache_parents
import cache_registration
import cache_rule
from cache_rule import SEEDS, ROUNDS, MID, WORKLOADS, LANES, rate, checkpoint, digest, require
import queue_relay as prior
from queue_relay import PAST, PAST_SHA
from queue_span import queue
from span_window import _bind
import sustained_fork


EXE = '.neural/progress-e1007'
SIM = '0d7135daf37b8ef3b8a401af508ed96ddd58034705c451351d5eeb73d284af20'
CROSSOVER = cache_gate.Gate(tuple(SEEDS))
FROZEN = 'bf28838196be8067ff2dcca674089bcc031e86332515e21ca65c46cc6765d33b'
# Pin the E1031 client and E964 builder without importing the operator's
# referee overlay, the learner's resident layout or either native library.
REFEREE = {'native_audit.py': 'cd7bb89fa5e3fa838516e50a3a25af1b7583408dd3e4a21ad9b8ee361abb4294'}
STAGING = {'credit_stage.py': '278e582eb33edae05ec438848233bd842ccbc8098df35d517675222cf31e6927'}
MODULES = (cache_parents, cache_registration, cache_rule, sustained_fork)


def _fixed():
    inherited = prior._fixed()
    del inherited['warm_rate.py']
    require(digest(cache_parents.canonical(inherited)) == FROZEN, 'Changed frozen E859 learner')
    return inherited | REFEREE | STAGING | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n')) for m in MODULES}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(cache_rule.binding(manifest))}


# Each child re-enters this module. Recheck the complete prefix with the
# new library schedule before using a restored optimizer or publishing rows.
job = _bind(prior.job, SEEDS=SEEDS, EXE=EXE)
command = _bind(prior.command, checkpoint=checkpoint, SEEDS=SEEDS, rate=rate)
verify = _bind(prior.verify, SEEDS=SEEDS, rate=rate)
prefix = _bind(prior.prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, checkpoint=checkpoint, rate=rate,
               circuit_parents=cache_parents, CROSSOVER=CROSSOVER, verify=verify)
_summary = _bind(prior._summary, checkpoint=checkpoint, rate=rate)
_worker = contextmanager(_bind(unwrap(prior._worker), _fixed=_fixed, __file__=__file__, SEEDS=SEEDS,
                               EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS, verify=verify, prefix=prefix,
                               circuit_rule=cache_rule, command=command, _summary=_summary))
_relay = contextmanager(_bind(unwrap(prior.worker), _worker=_worker))


@contextmanager
def worker(script, smoke):
    cache_gate.check_libraries(queue.digest)
    with _relay(script, smoke):
        yield


child = _bind(prior.child, worker=worker, CROSSOVER=CROSSOVER)
main = _bind(prior.main, worker=worker, job=job)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
