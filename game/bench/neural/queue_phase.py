"""E556. Compare phase-weighted Scratch with ordinary PPO at identical settings."""
from contextlib import contextmanager
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_warm as warm
from queue_warm import driver, window_worker, queue, require, PAST, PAST_SHA, ROUNDS


SEEDS = {'phase-a': (839, 839), 'phase-b': (853, 853)}
TREATMENT = {'phase-a': 1, 'phase-b': 0}
EXE = '.neural/progress-e552'
SIM = 'a0073a296c37c232f1de6f000cc1c7f391c1561665a110ab1f84ef765a3068f1'
PARENTS = {
    'phase-a': '2d971bfa6b7f98d11de7960f8dfe92367834a7c0d36459ed79dae7a7581f8014',
    'phase-b': '270f3d180f0bf27e6dba90b1f92fe7966660c5dbb330508b40f7f335ecfcc2bb',
}
SCRIPTS = warm.SCRIPTS | {
    'span_parents.py': '3e847dffeb22e49aa1b73f6a18d75019c0aaf0d448fe8b1ee0c29479ed4525fb',
    'native.py': '9b95fdb388c907ff4fea279388a69147f64a2aa89cc422dd50ce2827bce4a331',
    'warm_rate.py': 'd45395e19b2057fee31a543fdf2d22b7753a614b4dcfe301d447b164787f6f5b',
    'phase_actor.py': 'c1c05aa99518c92ada0326b43029020b40fb15d25f3b593d96c7276a2ab281ab',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('phase-a', 'cdce2161131614e585526e57b14b227a2b1b1bfd0fb351cbad5e6c4ff77e311d'),
    ('phase-b', '4d45918a4e5891e1700fe575912f9cc59d3c12e8fcfbf958055abd7d5baaf116'),
) for i in (0, 1)}


def job(argv):
    with patch.object(warm, 'SEEDS', SEEDS):
        request = warm.job(argv)
    require(argv[-1] == '--smoke' or argv[-1] == EXE, 'Wrong phase simulator')
    return request


@contextmanager
def worker():
    prefix = warm._prefix

    def verified(adapter, lane, count, smoke):
        steps = prefix(adapter, lane, count, smoke)
        slot = ('lane0', 'lane1').index(lane.name)
        enabled = slot == TREATMENT[lane.parent.name]
        for i in range(count):
            log = queue.read(lane/f'{i:04d}.ready.json')['log']
            timer = log[-1]
            require(timer['effective_entropy'] == timer['warm_rate']['entropy'] == .003
                    and timer['warm_rate']['phase_weight'] is enabled, 'Wrong phase settings')
            adapter.verify(timer['phase_weights'], enabled, log[-4]['decisions'])
        return steps

    # Neither lane gets a lower rate. Keep the matched opening and credit
    # comparison inside queue_warm before evaluating any resulting checkpoint.
    with (patch.multiple(warm, __file__=__file__, SEEDS=SEEDS, SCRIPTS=SCRIPTS, PARENTS=PARENTS,
                         TREATMENT=dict.fromkeys(SEEDS), WORKLOADS=WORKLOADS, _prefix=verified),
          patch.multiple(warm.pair, EXE=EXE, SIM=SIM),
          patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS),
          patch.object(driver.prior, 'SCRIPTS', SCRIPTS),
          patch.object(window_worker, '__file__', __file__)):
        yield


def child(folder, slot):
    with worker():
        return warm.child(folder, slot)


def main(argv):
    import group_panels
    job(argv)
    with worker(), patch.object(warm.curve, 'evaluate', group_panels.evaluate):
        return warm.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
