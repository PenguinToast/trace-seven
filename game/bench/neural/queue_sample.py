"""Restart the matched Scratch block-sampling study at audited update boundaries."""
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue as driver

ARMS = ('control', 'uniform', 'priority')
SCRIPTS = {
    'native.py': 'd4f86470b0cea2c8cb2af6436d916d5a374d712253f15361e20293ce75606f99',
    'native_trial.py': '8ad3b7981b145aebd22aae192a1b5f5e6cb245c454eadfba0379c8fe97cca6c1',
    'learning.py': '59d051d132b32e4b7ab4e4f98623aa9a080b1cb3487d23be28a9f06d92aa962c',
    'ppo_blocks.py': '09420549011ce95abcaaf1b87fb0ce0a7c29e2c4438d90370dfaef7a364e1ede',
    'sample_epochs.py': '7bca576c645143d38909b4ac993cf364ce29466f8a0f5d5a4096d7d707c1586b',
}


def main(argv):
    script = Path(argv[2] if argv[0] == '--arm' else argv[0])
    for name, expected in SCRIPTS.items():
        if driver.queue.digest(script.with_name(name)) != expected:
            raise ValueError('Unrecognized sampling module ' + name)
    launch = driver.run

    def compare(script, options):
        import native_trial as trial

        args = trial.arguments(options)
        if (not getattr(args, 'sample_order', None) or not args.control_cache or args.validate
                or args.iterations != (2 if args.smoke else 16)):
            raise ValueError('Expected the matched block-sampling study')
        # Only the generic queue harness reads this alias to identify the parent.
        header = SimpleNamespace(**vars(args), catalogue='scratch')
        run = trial.run
        with patch.multiple(trial, arguments=lambda _: header, run=lambda _: run(args)):
            launch(script, options)
        # Take every midpoint after all three endpoints have been committed.
        # Neither a score nor the availability of a backup selects an arm.
        idx = args.iterations // 2 - 1
        for arm in trial.learning_arms(args):
            folder = args.directory / arm
            checkpoint = folder / f'{idx:04d}.pt'
            expected = driver.queue.read(folder / f'{idx:04d}.ready.json')['files']['.pt']
            if trial.digest(checkpoint) != expected:
                raise ValueError('Uncommitted sample midpoint')
            trial.evaluate_candidate(args, arm + '-mid', checkpoint, 'v9-pass')
            if trial.digest(checkpoint) != expected:
                raise ValueError('Changed sample midpoint')

    with patch.multiple(driver, TRIAL=SCRIPTS['native_trial.py'], WORKER=SCRIPTS['native.py'],
                        ARMS=ARMS, run=compare, __file__=__file__):
        driver.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
