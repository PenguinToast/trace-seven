"""E859. Continue E851's four optimizers on the next audited full-pool schedule."""
from contextlib import contextmanager
from inspect import unwrap
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_gate
import completed_gate
import queue_circuit as prior
from queue_circuit import PAST, PAST_SHA
import relay_parents
import relay_registration
import relay_rule
from relay_rule import SEEDS, ROUNDS, MID, WORKLOADS, LANES, rate, checkpoint, digest, require
from span_window import _bind


EXE = '.neural/progress-e869'
SIM = '37bf39e6334e698423495a3f67a17d1b7471ccaf0eb7d550a479b964412d7228'
CROSSOVER = completed_gate.Gate(tuple(SEEDS))
# These three files are the only E856 replacements in the learner package.
STAGING = {
    'arena.py': 'f074ad15e6cab1585301b8f424f8412d2fe3bc076454efc6d681746f1c3792ed',
    'stream_epoch.py': '6db7a86d846a0ee44a5d6e6610b54bcc29e97db5d8060a61223ad0ab7a249467',
    'completed_carry.py': '3f0c9d20833b282f5ce3b44fb5068218bf1a3aaf0d2fe9b65461b5dc66f66e67',
}


def _fixed():
    modules = (relay_parents, relay_registration, relay_rule)
    return prior._fixed() | STAGING | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n')) for m in modules}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(relay_rule.binding(manifest))}


# Inherit the full two-pass, independent-verification and recovery contracts.
# No edits to E851's worker sources or mutations to the operator's old reader.
job = _bind(prior.job, SEEDS=SEEDS, EXE=EXE)
command = _bind(prior.command, checkpoint=checkpoint, SEEDS=SEEDS, rate=rate)
verify = _bind(circuit_gate.verify, SEEDS=SEEDS, rate=rate)
prefix = _bind(prior.prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, checkpoint=checkpoint, rate=rate,
               circuit_parents=relay_parents, CROSSOVER=CROSSOVER, verify=verify)
_summary = _bind(prior._summary, checkpoint=checkpoint, rate=rate)
_worker = contextmanager(_bind(unwrap(prior.worker), _fixed=_fixed, __file__=__file__, SEEDS=SEEDS,
                               EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS, verify=verify, prefix=prefix,
                               circuit_rule=relay_rule, command=command, _summary=_summary))


@contextmanager
def worker(script, smoke):
    require(prior.queue.digest(completed_gate.LIBRARY) == completed_gate.PIN, 'Wrong completion library')
    with _worker(script, smoke):
        yield


child = _bind(prior.child, worker=worker, CROSSOVER=CROSSOVER)
main = _bind(prior.main, worker=worker, job=job)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
