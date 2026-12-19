"""E549. Compare two late Scratch entropy coefficients and pair warm development panels."""
from contextlib import contextmanager
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_warm as warm
from queue_warm import driver, window_worker, queue, require, PAST, PAST_SHA, ROUNDS


SEEDS = {'group-a': (827, 827), 'group-b': (829, 829)}
TREATMENT = {'group-a': 1, 'group-b': 0}
EXE = '.neural/progress-e534'
SIM = '7bee247bf6e4615cc49b920c7945ba12ab7b6743df20caa629df15b498cbc028'
PARENTS = {
    'group-a': '2d971bfa6b7f98d11de7960f8dfe92367834a7c0d36459ed79dae7a7581f8014',
    'group-b': '270f3d180f0bf27e6dba90b1f92fe7966660c5dbb330508b40f7f335ecfcc2bb',
}
SCRIPTS = warm.SCRIPTS | {
    'span_parents.py': '3e847dffeb22e49aa1b73f6a18d75019c0aaf0d448fe8b1ee0c29479ed4525fb',
    'native.py': '2f7002be826bf0f50cdbf0c5e24f390da1b6693d44df095867b2e297f13fb33f',
    'warm_rate.py': 'a4cc1ce445487ecbb4c4165dc87ee994d13637097aa9e78af81cf7946eb75273',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('group-a', '376b40c0ed835eaa4971dc66b7b4eb009e82751a47affe3a7e02afca208709ac'),
    ('group-b', 'c0f76f346600444f1b42c1fde545d8369f3a9bcc6bf86aa579dcc4e5f45bafc2'),
) for i in (0, 1)}


def job(argv):
    with patch.object(warm, 'SEEDS', SEEDS):
        request = warm.job(argv)
    require(argv[-1] == '--smoke' or argv[-1] == EXE, 'Wrong group simulator')
    return request


@contextmanager
def worker():
    prefix = warm._prefix

    def verified(adapter, lane, count, smoke):
        steps = prefix(adapter, lane, count, smoke)
        slot = ('lane0', 'lane1').index(lane.name)
        entropy = .009 if slot == TREATMENT[lane.parent.name] else .003
        for i in range(count):
            timer = queue.read(lane/f'{i:04d}.ready.json')['log'][-1]
            require(timer['effective_entropy'] == timer['warm_rate']['entropy'] == entropy,
                    'Wrong entropy in warm prefix')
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
