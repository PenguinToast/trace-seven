"""Run the compact conversion comparison with resumable updates and two fixed scoring points."""
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue as driver


SCRIPTS = {
    'native.py': 'f4e6bd8123990e56679433f2a3b0b862971dc02d162e7dac5a05ba66496e5c23',
    'native_trial.py': 'de3be3cbb60c40c904d72ce14f6356103a2da3f1163967a621683ce5548a4bfe',
    'native_schedule.py': 'aeae7c8b817feaa5189a836a4f94493741507a3182c6268ea40ece2bc917c24e',
    'native_audit.py': 'f9be811774b9c6d4906aff593014d41278b0fdc7d1c527ad1691132d169710ff',
    'benchmark_prefill.py': '4041be004458061d285d4e65360e3693951887d5de61d926fe3f684eabfe6b0d',
}


def midpoints(trial, args):
    # Score only after both endpoints are committed. Never select a checkpoint
    # by its scores or interrupt the AdamW trajectory at the rate transition.
    i = args.iterations // 2 - 1
    for arm in ('control', 'boost'):
        folder = args.directory / arm
        checkpoint = folder / f'{i:04d}.pt'
        expected = driver.queue.read(folder / f'{i:04d}.ready.json')['files']['.pt']
        if trial.digest(checkpoint) != expected:
            raise ValueError('Uncommitted conversion midpoint')
        trial.evaluate_candidate(args, arm + '-mid', checkpoint, 'v9-pass')
        if trial.digest(checkpoint) != expected:
            raise ValueError('Changed conversion midpoint')


def main(argv):
    script = Path(argv[2] if argv[0] == '--arm' else argv[0])
    for name, expected in SCRIPTS.items():
        if driver.queue.digest(script.with_name(name)) != expected:
            raise ValueError('Unrecognized conversion module ' + name)
    launch = driver.run

    def compare(script, options):
        import native_trial as trial

        args = trial.arguments(options)
        if (not getattr(args, 'boost_order', None) or not args.control_cache or args.validate
                or not args.smoke and args.iterations != 32):
            raise ValueError('Expected the complete conversion study')
        # The shared recovery harness needs the name of the parent lane.
        header = SimpleNamespace(**vars(args), catalogue='scratch')
        run = trial.run
        with patch.multiple(trial, arguments=lambda _: header, run=lambda _: run(args)):
            launch(script, options)
        midpoints(trial, args)

    with patch.multiple(driver, TRIAL=SCRIPTS['native_trial.py'], WORKER=SCRIPTS['native.py'],
                        ARMS=('control', 'boost'), run=compare, __file__=__file__):
        driver.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
