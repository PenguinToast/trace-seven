"""E542. Two independent, 240-update continuations per E475 standard endpoint.

Use E449's original lane-specific deals and E475's optimizer and prefix
checks. Only the parent is common within a job. No paired opener, rate
intervention or change to the two-pass training recipe. Pilot jobs retain
the four-update E475 sparse restart and score updates 1 and 4.
"""
from contextlib import contextmanager, nullcontext
import inspect
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_warm as warm
from queue_warm import PAST, PAST_SHA, curve, driver, queue, require, window_worker


ROUNDS, MID = 240, 120
SEEDS = {'span-a': (769, 773), 'span-b': (787, 797)}
PARENTS = {
    'span-a': '2d971bfa6b7f98d11de7960f8dfe92367834a7c0d36459ed79dae7a7581f8014',
    'span-b': '270f3d180f0bf27e6dba90b1f92fe7966660c5dbb330508b40f7f335ecfcc2bb',
}
EXE = '.neural/progress-e534'
SIM = '7bee247bf6e4615cc49b920c7945ba12ab7b6743df20caa629df15b498cbc028'
SCRIPTS = warm.SCRIPTS | {
    'warm_rate.py': '3698f63a8c771582de33b228033da93f11a4f24c089d738632135185244461e9',
    'span_parents.py': '3e847dffeb22e49aa1b73f6a18d75019c0aaf0d448fe8b1ee0c29479ed4525fb',
}
WORKLOADS = {
    'span-a-0': '8fc243b5422938ec3bacbafa5ed7cc486cca4e51bc03888b73fb834c597217db',
    'span-a-1': '4f488e487a7372414c1e571ea9178d00d4ce02379a13ead625bc187812bdb5a1',
    'span-b-0': '0dd6b9c9e95daab05f99da34cca43736d1e5e25e7300d1db8250fd557adbfb5e',
    'span-b-1': '0f8c34498cc2a0c58c20bc35c42a210eb7ef2a58f24416cce185b8e59e672f27',
}


def job(argv):
    smoke = argv[-1:] == ['--smoke']
    args = argv[:-1] if smoke else argv
    require(len(args) == 10 and args[2:5] == ['--window-curve', str(ROUNDS), '--scratch']
            and args[6::2] == ['--past', '--exe'] and args[1] in {'.neural/'+k for k in SEEDS}
            and args[5] == f'.neural/study/{Path(args[1]).name}/parent.pt'
            and args[7] == PAST and (smoke or args[9] == EXE), 'Expected a canonical span continuation')
    return dict(name=Path(args[1]).name, args=args, outputs=[args[1], args[1]+'-controls'])


def _adapt(fn, old, new):
    """Keep legacy payloads byte stable and resolve hooks from the original module."""
    source = inspect.getsource(fn)
    require(source.count(old) == 1, 'Unexpected span hook in '+fn.__name__)
    namespace = {}
    exec(compile(source.replace(old, new), fn.__code__.co_filename, 'exec'), fn.__globals__, namespace)
    return namespace[fn.__name__]


@contextmanager
def _worker(smoke):
    scope = nullcontext()
    if not smoke:
        import span_window
        scope = span_window.scope()
    # No lane gets the lower rate. Keep warm._prefix's exact rate, inherited
    # age and per-pass checks for both new and previously committed updates.
    with (scope, patch.multiple(warm, __file__=__file__, SEEDS=SEEDS, PARENTS=PARENTS,
                                SCRIPTS=SCRIPTS, WORKLOADS=WORKLOADS, ROUNDS=ROUNDS,
                                TREATMENT=dict.fromkeys(SEEDS), job=job),
          patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS, job=job),
          patch.multiple(driver.prior, ROUNDS=ROUNDS, SCRIPTS=SCRIPTS),
          patch.object(window_worker, '__file__', __file__)):
        if smoke:
            yield
            return
        # Parent, child restore and scoring must agree on which files survive.
        def midpoint(fn):
            return _adapt(fn, ' else 16\n', f' else {MID}\n')

        with (patch.object(driver, 'main', midpoint(driver.main)),
              patch.object(window_worker, 'child', midpoint(window_worker.child)),
              patch.multiple(curve, evaluate=midpoint(curve.evaluate),
                             main=_adapt(curve.main, 'timeout=4200', 'timeout=18000'))):
            yield


def child(folder, slot):
    info = queue.read(folder/'run.json')
    smoke = info['smoke']
    require(type(smoke) is bool and info['rounds'] == (4 if smoke else ROUNDS), 'Changed span length')
    with _worker(smoke):
        return warm.child(folder, slot)


def main(argv):
    job(argv)
    with _worker(argv[-1] == '--smoke'):
        # Go straight to the independent E449 setup. E455 would generate the
        # first workload only, then copy it into both lanes.
        independent = _adapt(warm.main,
            "trial.check_prefix(root/'lane0', root/'lane1', 1, identical_updates=False)",
            "require(queue.digest(root/'lane0-workload.json') != queue.digest(root/'lane1-workload.json'), "
            "'Repeated span workload')")
        with patch.object(warm.pair, 'main', driver.main):
            return independent(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
