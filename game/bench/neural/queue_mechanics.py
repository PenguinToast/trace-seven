"""E770. Two late Scratch parents, crossed slots, both with shared two-pass PPO."""
from contextlib import ExitStack, contextmanager
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_shared as prior
from queue_shared import EXE, LIB, LIB_SHA, ROUNDS, SIM, driver, queue, require, warm, window_worker

SEEDS = {'mechanics-a': (1217, 1217), 'mechanics-b': (1223, 1223)}
TREATMENT = {'mechanics-a': 1, 'mechanics-b': 0}
PARENTS = {name: prior.PARENTS['shared-'+name[-1]] for name in SEEDS}
SCRIPTS = prior.SCRIPTS | {
    'mechanics_rule.py': '3003c7b94b443484f0a428060def4899ad40974b9fd133ffcbb2aac5031bfdbf',
    'warm_rate.py': '445b8f513012ad4c307fc66337b33456379bb600175704603308015c9c8b2506',
    'native.py': 'd76b76726ae944ea46d7eb58122c7df577467c1f46ab70fb4e06daa9989c2fde',
    'encoder_graph.py': 'a8b2e33b93cbc525afdb641474818d13f5098f339d4e1532a35a5ebd010678b9',
    'learning.py': 'a12aba9d49a8380dca9080b00e357a8219395b6f0a1079e8a322d028f4bf31ef',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('mechanics-a', 'e1b968f6630220e009ed0a15039a8041f7c7d2a01105f0360a60408d66d03bd4'),
    ('mechanics-b', '7d0a856b61747910ad326eaef2b0845324b2c31a5f655df8b02765eda3c9cb6c'),
) for i in (0, 1)}


def job(argv):
    with patch.object(prior, 'SEEDS', SEEDS):
        return prior.job(argv)


def verify_log(log, expected):
    timer = log[-1]
    require(timer['effective_entropy'] == timer['warm_rate']['entropy'] == .003
            and timer['warm_rate']['shared'] is True and timer['shared']['enabled'] is True
            and timer['effective_mechanics'] == timer['warm_rate']['mechanics'] == expected
            and all(row['ppo'].get('mechanics_weight', .2) == expected and 'change_loss' in row['ppo']
                    for row in log[-3:-1]) and len(log) >= 3, 'Wrong effective mechanics loss')


@contextmanager
def worker():
    prefix, load = warm._prefix, warm._adapter

    def adapter(script):
        require(queue.digest(LIB) == LIB_SHA, 'Changed shared packer')
        module = load(script)
        import ordered_learner
        import shared_epoch
        for item in (ordered_learner, shared_epoch, sys.modules['mechanics_rule']):
            require(Path(item.__file__).resolve() == script.with_name(item.__name__+'.py').resolve(),
                    'Unexpected learner module')
        stack.enter_context(patch.object(ordered_learner, 'verify', shared_epoch.verify))
        return module

    def verified(module, lane, count, smoke):
        steps = prefix(module, lane, count, smoke)
        weight = 0. if lane.name == 'lane'+str(TREATMENT[lane.parent.name]) else .2
        for i in range(count):
            verify_log(queue.read(lane/f'{i:04d}.ready.json')['log'], weight)
        return steps

    with (ExitStack() as stack,
          patch.multiple(warm, __file__=__file__, SEEDS=SEEDS, SCRIPTS=SCRIPTS, PARENTS=PARENTS,
                         TREATMENT=dict.fromkeys(SEEDS), WORKLOADS=WORKLOADS, _prefix=verified, _adapter=adapter),
          patch.multiple(warm.pair, EXE=EXE, SIM=SIM),
          patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS),
          patch.object(driver.prior, 'SCRIPTS', SCRIPTS),
          patch.object(window_worker, '__file__', __file__)):
        yield


def main(argv):
    import group_panels
    job(argv)
    with worker(), patch.object(warm.curve, 'evaluate', group_panels.evaluate):
        return warm.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        import early_duplex
        with worker(), early_duplex.install():
            warm.child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
