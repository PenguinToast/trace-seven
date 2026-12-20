"""E900. Four continuing E859 optimizers, with E901 as the only crossover."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_relay as prior
from queue_relay import EXE, SIM, PAST, PAST_SHA
from span_window import _bind
import stride_gate
import stride_parents
import stride_registration
import stride_rule
from stride_rule import SEEDS, ROUNDS, MID, WORKLOADS, LANES, rate, checkpoint, digest, require


CROSSOVER = stride_gate.Gate(tuple(SEEDS))
# Hash of the canonical E859 learner pins excluding its generated warm_rate.py.
FROZEN = 'bf28838196be8067ff2dcca674089bcc031e86332515e21ca65c46cc6765d33b'
# The operator stages stride_referee. The worker needs only the resulting client.
REFEREE = {'native_audit.py': '073c7ae50288f60437c09d95924a2f7fbaa9697f042c2b2de87ca4164f43dd56'}


def _fixed():
    inherited = prior._fixed()
    del inherited['warm_rate.py']
    require(digest(stride_parents.canonical(inherited)) == FROZEN, 'Changed frozen E859 learner')
    modules = (stride_parents, stride_registration, stride_rule)
    return inherited | REFEREE | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n')) for m in modules}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(stride_rule.binding(manifest))}


# Keep the E859 library checks and isolated two-pass worker. The only installed
# gate and receipt reader are Stride's, including on a sparse restart.
job = _bind(prior.job, SEEDS=SEEDS)
command = _bind(prior.command, checkpoint=checkpoint, SEEDS=SEEDS, rate=rate)
verify = _bind(prior.verify, SEEDS=SEEDS, rate=rate)
prefix = _bind(prior.prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, checkpoint=checkpoint, rate=rate,
               circuit_parents=stride_parents, CROSSOVER=CROSSOVER, verify=verify)
_summary = _bind(prior._summary, checkpoint=checkpoint, rate=rate)
_worker = contextmanager(_bind(unwrap(prior._worker), _fixed=_fixed, __file__=__file__, SEEDS=SEEDS,
                               WORKLOADS=WORKLOADS, verify=verify, prefix=prefix,
                               circuit_rule=stride_rule, command=command, _summary=_summary))
worker = contextmanager(_bind(unwrap(prior.worker), _worker=_worker))
child = _bind(prior.child, worker=worker, CROSSOVER=CROSSOVER)
main = _bind(prior.main, worker=worker, job=job)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
