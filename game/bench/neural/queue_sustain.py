"""E1148. Continue four Scratch learners with the corrected Rust actor."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sweep_gate
import sustain_parents
import sustain_registration
import sustain_rule
from sustain_rule import SEEDS, ROUNDS, MID, WORKLOADS, LANES, rate, checkpoint, digest, require
import queue_relay as prior
from queue_relay import PAST, PAST_SHA
from queue_span import queue
from span_window import _bind
import sustained_fork


EXE = '.neural/progress-e1147'
SIM = '85b3447f9f49ef01891d233492e1980c42bf79a7bea975b085b2dc45e4f70bd8'
CROSSOVER = sweep_gate.Gate(tuple(SEEDS))
FROZEN = 'bf28838196be8067ff2dcca674089bcc031e86332515e21ca65c46cc6765d33b'
# Pin the E1148 client and E964 builder without importing the operator's
# referee overlay, the learner's resident layout or either native library.
REFEREE = {'native_audit.py': 'c63cafffc6d81cf35d7ec0ece7da1cbc2412fe8df6b73a4fc9189eb2755eaba2'}
STAGING = {'credit_stage.py': '278e582eb33edae05ec438848233bd842ccbc8098df35d517675222cf31e6927'}
MODULES = (sustain_parents, sustain_registration, sustain_rule, sustained_fork)


def _fixed():
    inherited = prior._fixed()
    del inherited['warm_rate.py']
    require(digest(sustain_parents.canonical(inherited)) == FROZEN, 'Changed frozen E859 learner')
    return inherited | REFEREE | STAGING | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n')) for m in MODULES}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(sustain_rule.binding(manifest))}


# Each child re-enters this module. Recheck the complete prefix with the
# new referee schedule before using a restored optimizer or publishing rows.
job = _bind(prior.job, SEEDS=SEEDS, EXE=EXE)
command = _bind(prior.command, checkpoint=checkpoint, SEEDS=SEEDS, rate=rate)
verify = _bind(prior.verify, SEEDS=SEEDS, rate=rate)
prefix = _bind(prior.prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, checkpoint=checkpoint, rate=rate,
               circuit_parents=sustain_parents, CROSSOVER=CROSSOVER, verify=verify)
_summary = _bind(prior._summary, checkpoint=checkpoint, rate=rate)
_worker = contextmanager(_bind(unwrap(prior._worker), _fixed=_fixed, __file__=__file__, SEEDS=SEEDS,
                               EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS, verify=verify, prefix=prefix,
                               circuit_rule=sustain_rule, command=command, _summary=_summary))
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
