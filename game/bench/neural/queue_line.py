"""E1534. Train on the played Runner line from all four sealed Voyage starts."""
from contextlib import contextmanager
from functools import partial
from importlib import import_module
from inspect import unwrap
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import line_gate
import queue_voyage as base
from queue_voyage import SIM, command, digest, require, verify
from span_window import _bind
import sweep_gate


EXE = '.neural/progress-e1534'
SOURCES = ('line_credit.py', 'outlook_credit.py')


def _fixed(folder=HERE):
    """The operator pins LF sources. The worker checks its staged copies."""
    return base._fixed() | {
        name: digest((folder/name).read_bytes().replace(b'\r\n', b'\n')) for name in SOURCES}


scripts = _bind(base.scripts, _fixed=_fixed)


class Gate(sweep_gate.Gate):
    @contextmanager
    def install(self, folder, slot, queue, *, streamed=True):
        lane = Path(queue.read(folder/'run.json')['commands'][slot][1])
        device = self.jobs.index(lane.parent.name)
        with (super().install(folder, slot, queue, streamed=streamed),
              line_gate.install(folder, slot, queue, device)):
            yield

    def verify_marker(self, row, job, lane, i, *, smoke=False):
        tag = super().verify_marker(row, job, lane, i, smoke=smoke)
        line_gate.verify(row, job, lane, i, smoke=smoke)
        return tag


CROSSOVER = Gate(tuple(base.SEEDS))
job = _bind(base.job, EXE=EXE)
prefix = _bind(base.prefix, CROSSOVER=CROSSOVER)


@contextmanager
def worker(script, smoke):
    # The two credit modules live with the sealed learner, separate from
    # this harness. Keep Voyage's own worker and recovery reader untouched.
    folder = script.resolve(strict=True).parent
    setup = contextmanager(_bind(unwrap(base._worker), _fixed=partial(_fixed, folder),
                                 __file__=__file__, EXE=EXE, prefix=prefix))
    relay = contextmanager(_bind(unwrap(base._relay), _worker=setup))
    original = contextmanager(_bind(unwrap(base.worker), _relay=relay))
    with original(script, smoke):
        for name in SOURCES:
            module = import_module(Path(name).stem)
            require(Path(module.__file__).resolve() == folder/name, 'Wrong line learner module')
        yield


child = _bind(base.child, worker=worker, CROSSOVER=CROSSOVER)
main = _bind(base.main, worker=worker, job=job)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
