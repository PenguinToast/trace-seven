"""Restart E413 at independently audited compact 9 and 10 boundaries."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue as driver


ARMS = ('current', 'structured')
SCRIPTS = {
    'native.py': '17db3e17455e6f2cc4cb5fb659face11f306176e609eda739a51917809105f95',
    'native_trial.py': '3ba9417cc6c0dd60f9f6b2e83c7c09dc3c0976362e6308ac639d51eb67177043',
    'learning.py': '59d051d132b32e4b7ab4e4f98623aa9a080b1cb3487d23be28a9f06d92aa962c',
    'horizon_inputs.py': 'ee63e8519f581869bd007c677750df1b75f1fb27dba07258d649f1d94c94716d',
}


def compare(script, options, launch):
    import horizon_inputs
    import native_trial as trial

    args = trial.arguments(options)
    if (not getattr(args, 'run_order', None) or not args.control_cache or args.validate
            or args.iterations != (2 if args.smoke else 16)):
        raise ValueError('Expected the matched run history study')

    transfer = horizon_inputs.transfer_runs

    def initialize(source, past, path, base, profile):
        # The run-history path imports transfer_runs inside trial.run, so
        # queue_catalogue's ordinary trial.transfer hook cannot see it.
        # Recompute both originals and verify both evaluation references
        # even when both arms already have their final training markers.
        if path.parent != args.directory or path.name not in ('current.pt', 'structured.pt'):
            raise ValueError('Unexpected run history destination')
        with TemporaryDirectory(dir=path.parent) as tmp:
            fresh = Path(tmp)/'initial.partial'
            transfer(source, past, fresh, base, profile)
            if path.exists() and driver.queue.digest(path) != driver.queue.digest(fresh):
                raise ValueError('Changed transferred run history policy')
            fresh.replace(path)

    # The recovery header needs the full parent name. Keep trial arguments
    # and identity otherwise unchanged, including order and both seed streams.
    header = SimpleNamespace(**vars(args), catalogue='scratch')
    run = trial.run
    with (patch.object(horizon_inputs, 'transfer_runs', initialize),
          patch.multiple(trial, arguments=lambda _: header, run=lambda _: run(args))):
        launch(script, options)


def main(argv):
    script = Path(argv[2] if argv[0] == '--arm' else argv[0])
    for name, expected in SCRIPTS.items():
        if driver.queue.digest(script.with_name(name)) != expected:
            raise ValueError('Unrecognized run history module ' + name)
    launch = driver.run
    with patch.multiple(driver, TRIAL=SCRIPTS['native_trial.py'], WORKER=SCRIPTS['native.py'],
                        ARMS=ARMS, run=lambda s, opts: compare(s, opts, launch), __file__=__file__):
        driver.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
