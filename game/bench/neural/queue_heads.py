"""Resume paired Scratch attention trials on audited, committed rounds."""
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue as driver

# LF bytes in the immutable Linux experiment bundle.
WORKER = 'e6c61dbd123238443559018a0f9b935ffd84ff6e5f17d570f6b9a908b3954a71'
TRIAL = '19b11043e7fdacf2b861a9915afcc170942a6eaa73f467656f7d61fddac7c4a7'


def main(argv):
    launch = driver.run

    def heads(script, options):
        import native_trial as trial

        args = trial.arguments(options)
        if getattr(args, 'heads', None) != 'scratch':
            raise ValueError('Expected a Scratch attention comparison')
        # Only the original recovery harness uses catalogue to locate the
        # parent. Give the experiment its exact, unmodified arguments.
        header = SimpleNamespace(**vars(args), catalogue=args.heads)
        run = trial.run
        with patch.multiple(trial, arguments=lambda _: header, run=lambda _: run(args)):
            launch(script, options)

    with patch.multiple(driver, TRIAL=TRIAL, WORKER=WORKER, ARMS=('control', 'attention'),
                        run=heads, __file__=__file__):
        driver.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
