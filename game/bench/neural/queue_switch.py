"""E546. Run four new continuations with a counterbalanced backend schedule."""
from contextlib import contextmanager
import inspect
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_warm as warm
from queue_warm import driver, window_worker, queue, require, PAST, PAST_SHA, ROUNDS


SEEDS = {'switch-a': (809, 811), 'switch-b': (821, 823)}
EXE = '.neural/progress-e534'
SIM = '7bee247bf6e4615cc49b920c7945ba12ab7b6743df20caa629df15b498cbc028'
PARENTS = {
    'switch-a': '2d971bfa6b7f98d11de7960f8dfe92367834a7c0d36459ed79dae7a7581f8014',
    'switch-b': '270f3d180f0bf27e6dba90b1f92fe7966660c5dbb330508b40f7f335ecfcc2bb',
}
WORKLOADS = {
    'switch-a-0': '88dfc9d5f37cbfd9d7fa99b62ff5f23909b8171bb566385a1e60fbfd9effde83',
    'switch-a-1': '70edbb2911521319233126d16fe5692902f44377c8a107a52bbff6623e382eed',
    'switch-b-0': 'cf653a46da9d30293b4a75efaf56403ff44b3d26704a5d74c090e4874d8dd9e7',
    'switch-b-1': '9049cb9ff85d6af93ba3c84423526c059d7510e19bd66a5c71f862ca7fc3605b',
}
SCRIPTS = warm.SCRIPTS | {
    'span_parents.py': '3e847dffeb22e49aa1b73f6a18d75019c0aaf0d448fe8b1ee0c29479ed4525fb',
    'native.py': 'a322fecdce9d60004a6d7012e77928d1317faebee35d29577d112c3d8aa18859',
    'warm_rate.py': 'b9c59a9c2142e1ac9434784a94d0b9e58abe88dd942a6f612e6593ce8da71436',
    'switch_overlay.py': 'c9a54154522c6effae73734223bfdd6710120930cdcd32411374ca7c33733e04',
    'ordered_actor.py': '180964790b7843327a8796e4d8e551e31ee36a6e147ee4599fd213f2c58281ac',
    'ordered_submit.py': '2532a63067c7c54fa8f55d4d74572f15686b340f1e2643063262c52e1c24d06a',
    'arena.py': '846e66839a4a515b0220e78818b5b6f6baa3d939b20e5f6de737fba303750270',
    'learning.py': 'f6bb7ddffd6a66f0c6e556b50ce29022e8204d7fe9563b6a528725a0405f68aa',
    'ordered_learner.py': '52ae67032e656263dd4da2e3564dd94289f1ef88a5b3a5edf88e562d654aaee3',
    'actor_speed.py': '4dc38847b9f58d5ecde250b500fc84927ed9a779e5e7137dd3ff4006f7b85195',
    'actor_compact.py': '711f69ef5c84bb56dc21f38765fce0082a6fa217a034acbb6f521782d8c963cc',
}


def job(argv):
    with patch.multiple(warm, SEEDS=SEEDS):
        request = warm.job(argv)
    require(argv[-1] == '--smoke' or argv[-1] == EXE, 'Wrong switch simulator')
    return request


@contextmanager
def worker():
    prefix = warm._prefix

    def checked(adapter, lane, count, smoke):
        import switch_overlay
        require(Path(switch_overlay.__file__).resolve() == Path(adapter.__file__).with_name('switch_overlay.py').resolve()
                and switch_overlay.SEEDS == SEEDS, 'Wrong switch implementation')
        steps = prefix(adapter, lane, count, smoke)
        for i in range(count):
            switch_overlay.verify(queue.read(lane/f'{i:04d}.ready.json')['log'], lane.parent.name, i, smoke=smoke)
        return steps

    with (patch.multiple(warm, __file__=__file__, SEEDS=SEEDS, WORKLOADS=WORKLOADS, PARENTS=PARENTS,
                         SCRIPTS=SCRIPTS, TREATMENT=dict.fromkeys(SEEDS), _prefix=checked),
          patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS),
          patch.object(driver.prior, 'SCRIPTS', SCRIPTS),
          patch.object(window_worker, '__file__', __file__)):
        yield


def child(folder, slot):
    with worker():
        return warm.child(folder, slot)


def main(argv):
    job(argv)
    # Keep the sealed E475 optimizer and E449 sparse restore. Fresh independent
    # schedules replace the matched-deal generator and its shared opening check.
    source = inspect.getsource(warm.main)
    shared = "trial.check_prefix(root/'lane0', root/'lane1', 1, identical_updates=False)"
    require(source.count(shared) == 1, 'Changed warm setup')
    namespace = {}
    exec(compile(source.replace(shared,
         "require(queue.digest(root/'lane0-workload.json') != queue.digest(root/'lane1-workload.json'), "
         "'Repeated switch workload')"), warm.__file__, 'exec'), vars(warm), namespace)
    with worker(), patch.object(warm.pair, 'main', driver.main):
        namespace['main'](argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
