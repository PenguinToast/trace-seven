"""Resume both arms of the pinned uncertainty-clock comparison.

Catalogue's worker recovers audited PPO rounds. Partial archives deliberately
omit panels, so both matched development evaluations run again on recovery.
"""
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue as driver

WORKER = 'd08c9ac8992021aa66740fb8dc86723af455be1621e8bbda073ed60fcbb5652c'
TRIAL = '294533e55a319556a82c2ba598c447edbea67db52442e6fc214fdae5277e5737'


def main(argv):
    launch = driver.run

    def uncertainty(script, options):
        import native_trial as trial

        args = trial.arguments(options)
        lane = getattr(args, 'uncertainty_gae', None)
        if lane not in ('scratch', 'imitation'):
            raise ValueError('Expected an uncertainty clock comparison')
        # The outer recovery harness uses catalogue only to select the parent
        # for its receipt. Pass the original arguments to the actual trial.
        header = SimpleNamespace(**vars(args), catalogue=lane)
        run = trial.run
        with patch.multiple(trial, arguments=lambda _: header, run=lambda _: run(args)):
            launch(script, options)

    # Child arms re-enter the shim and check both snapshot files separately.
    with patch.multiple(driver, TRIAL=TRIAL, WORKER=WORKER, ARMS=('control', 'uncertainty'),
                        run=uncertainty, __file__=__file__):
        driver.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
