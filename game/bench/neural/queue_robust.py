"""Restore a matched Scratch bounded actor study at audited PPO boundaries."""
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue as driver

# LF bytes in the frozen Linux worker. Always verify both processes.
WORKER = '43ce6b8cf0a3aeeac7f817bfb1aedbd37fc58ff7a6c4729ba0c081ce3b84b151'
TRIAL = '7d0e0ddf44f189ac7c090087f7b53d8778854e7973251177b4ce5069477c84fa'


def main(argv):
    launch = driver.run

    def bounded(script, options):
        import native_trial as trial

        args = trial.arguments(options)
        if not getattr(args, 'bounded_order', None):
            raise ValueError('Expected paired actor treatments')
        # Catalogue's snapshot identity needs the name of the full parent.
        # The study always sees its unmodified arguments.
        header = SimpleNamespace(**vars(args), catalogue='scratch')
        run = trial.run
        with patch.multiple(trial, arguments=lambda _: header, run=lambda _: run(args)):
            launch(script, options)

    with patch.multiple(driver, TRIAL=TRIAL, WORKER=WORKER, ARMS=('control', 'bounded'),
                        run=bounded, __file__=__file__):
        driver.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
