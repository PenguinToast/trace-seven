"""Restart the pinned Scratch rate comparison at audited round boundaries.

The queue signature includes this shim and the unmodified Catalogue harness.
Only training is checkpointed. All four development panels rerun on restore.
"""
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue as driver

WORKER = 'a88a0929b936235d9299e959addbd0957024215bcf9d534f7b70e82c88179536'
TRIAL = '83cc64ec56bf8bdee5d134596117786c6f23cd072b90af6dde541e920e4dffc7'


# Matched Rate B/C replications reuse the E160 worker. Never mix the
# historical and replication harnesses, including on a resumed arm.
REPLICATION_WORKER = '99434a3f464f2dbcc58440dfa8bde5b370d2af5c55e4382dda4b17d948ed547f'
REPLICATION_TRIAL = '31514915c3622c49a32df210d7b22cc6982658c64d93a2d59f0f3dcfa0f12cbf'


def main(argv):
    launch = driver.run
    script = Path(argv[2] if argv[0] == '--arm' else argv[0])
    worker, trial_pin = WORKER, TRIAL
    if driver.queue.digest(script.with_name('native.py')) == REPLICATION_WORKER:
        worker, trial_pin = REPLICATION_WORKER, REPLICATION_TRIAL

    def rate(script, options):
        import native_trial as trial

        args = trial.arguments(options)
        if getattr(args, 'rate', None) != 'scratch':
            raise ValueError('Expected a Scratch rate comparison')
        # Only the outer harness needs a catalogue lane for input hashes.
        # The actual trial gets the unmodified rate arguments and treatments.
        header = SimpleNamespace(**vars(args), catalogue=args.rate)
        run = trial.run
        with patch.multiple(trial, arguments=lambda _: header, run=lambda _: run(args)):
            launch(script, options)

    # Re-enter this shim in each arm so both processes check the rate pins.
    with patch.multiple(driver, TRIAL=trial_pin, WORKER=worker, ARMS=('control', 'higher'),
                        run=rate, __file__=__file__):
        driver.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
