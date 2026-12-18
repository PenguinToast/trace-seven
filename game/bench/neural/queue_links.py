"""Restore a matched Scratch observation study at audited PPO boundaries."""
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue as driver

# LF bytes in the frozen Linux worker. Always verify both processes.
WORKER = 'ef2189fc2b5b145fe2501b1a760a3bd07cddfd4774efe7469573e3ce3acd409d'
TRIAL = 'e193a0456f49be721fc45de925b9d0c2fdc91588d15c45b3fb92467924eb1666'


def main(argv):
    launch = driver.run

    def links(script, options):
        import native_trial as trial

        args = trial.arguments(options)
        if not getattr(args, 'link_order', None):
            raise ValueError('Expected paired link profiles')
        # Catalogue's snapshot identity needs the name of the full parent.
        # The study always sees its unmodified arguments.
        header = SimpleNamespace(**vars(args), catalogue='scratch')
        run = trial.run
        with patch.multiple(trial, arguments=lambda _: header, run=lambda _: run(args)):
            launch(script, options)

    with patch.multiple(driver, TRIAL=TRIAL, WORKER=WORKER, ARMS=('access', 'current'),
                        run=links, __file__=__file__):
        driver.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
