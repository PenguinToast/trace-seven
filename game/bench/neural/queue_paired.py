"""Resume the E280 Scratch comparison at audited PPO boundaries."""
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue as driver

# LF bytes of both scripts in the frozen Linux worker.
WORKER = 'a566c5a2ba26300c314422d24f993b34babc2d697b66dde834458ba3c2362388'
TRIAL = 'cf1445b275ebec27b1ce69a2fbc1aef9fa498f72436f64f85371e16e412229d2'
SCRIPTS = {
    'arena.py': '7b473d1bdaf7da28dde855f1cdb0497d9a10287976951c90dd5db875c4281e2b',
    'paired_actor.py': '314cdcda35d2d983f0e94909d6b079ec42061622982a0c7fda769b877494f539',
}


def main(argv):
    script = Path(argv[2] if argv[0] == '--arm' else argv[0])
    for name, expected in SCRIPTS.items():
        if driver.queue.digest(script.with_name(name)) != expected:
            raise ValueError('Paired actor code changed')
    launch = driver.run

    def paired(script, options):
        import native_trial as trial

        args = trial.arguments(options)
        if not getattr(args, 'paired_actor_order', None):
            raise ValueError('Expected paired actor treatments')
        # Bind the full Scratch parent in the queue identity, keeping the
        # original arguments and execution order for the actual study.
        header = SimpleNamespace(**vars(args), catalogue='scratch')
        run = trial.run
        with patch.multiple(trial, arguments=lambda _: header, run=lambda _: run(args)):
            launch(script, options)

    with patch.multiple(driver, TRIAL=TRIAL, WORKER=WORKER, ARMS=('control', 'joint'),
                        run=paired, __file__=__file__):
        driver.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
