"""Resume E367's three Runner critic treatments at audited update boundaries."""
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue as driver

ARMS = ('control', 'longer', 'scaled')
SCRIPTS = {
    'native.py': 'fcf66cd07cddd34d5b120b855812967886092ae88872db5798472be05c424607',
    'native_trial.py': '7197ab8faf8840e8094f7863df82b8293a704fb32787f017c0b700e79cc3f746',
    'learning.py': '59d051d132b32e4b7ab4e4f98623aa9a080b1cb3487d23be28a9f06d92aa962c',
}


def compare(script, options, launch):
    import native_trial as trial

    args = trial.arguments(options)
    if (not getattr(args, 'horizon_order', None) or not args.control_cache or args.validate
            or args.iterations != (2 if args.smoke else 16)):
        raise ValueError('Expected the matched Runner critic study')
    import horizon_inputs

    # Keep the original CLI for the trial and the recovery identity. Only
    # queue_catalogue needs the alias to locate the pinned full reference.
    header = SimpleNamespace(**vars(args), catalogue='scratch')
    run = trial.run
    with patch.multiple(trial, arguments=lambda _: header, run=lambda _: run(args),
                        transfer=horizon_inputs.transfer, _HORIZON_QUEUE=True):
        launch(script, options)

    # Evaluate every midpoint only after all three endpoints are committed.
    idx = args.iterations // 2 - 1
    for arm in trial.learning_arms(args):
        folder = args.directory / arm
        checkpoint = folder / f'{idx:04d}.pt'
        expected = driver.queue.read(folder / f'{idx:04d}.ready.json')['files']['.pt']
        if trial.digest(checkpoint) != expected:
            raise ValueError('Uncommitted horizon midpoint')
        trial.evaluate_candidate(args, arm + '-mid', checkpoint, 'v9-pass')
        if trial.digest(checkpoint) != expected:
            raise ValueError('Changed horizon midpoint')


def main(argv):
    script = Path(argv[2] if argv[0] == '--arm' else argv[0])
    for name, expected in SCRIPTS.items():
        if driver.queue.digest(script.with_name(name)) != expected:
            raise ValueError('Unrecognized horizon module ' + name)
    launch = driver.run
    with patch.multiple(driver, TRIAL=SCRIPTS['native_trial.py'], WORKER=SCRIPTS['native.py'],
                        ARMS=ARMS, run=lambda s, opts: compare(s, opts, launch), __file__=__file__):
        driver.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
