"""Resume a matched Scratch decision-critic trial at audited PPO boundaries."""
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_catalogue as driver

# LF bytes of both scripts in the frozen Linux worker.
WORKER = 'a4097e997c6cc69d67b662d741f8675e335fd94e4bd9fbe29500c65b66f378fb'
TRIAL = '62358ca428bc27c3520a660e126010288efedc0e4fab854cfa23003bc8c79748'


def main(argv):
    launch = driver.run

    def focused(script, options):
        import native_trial as trial

        args = trial.arguments(options)
        if not getattr(args, 'decision_critic_order', None):
            raise ValueError('Expected paired decision-critic treatments')
        # Bind the full Scratch parent in the queue identity, keeping the
        # original arguments and execution order for the actual study.
        header = SimpleNamespace(**vars(args), catalogue='scratch')
        run = trial.run
        with patch.multiple(trial, arguments=lambda _: header, run=lambda _: run(args)):
            launch(script, options)

    with patch.multiple(driver, TRIAL=TRIAL, WORKER=WORKER, ARMS=('control', 'focused'),
                        run=focused, __file__=__file__):
        driver.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
