"""E565. Compare a lagged Runner baseline with ordinary PPO at identical settings."""
from contextlib import contextmanager
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_warm as warm
from queue_warm import driver, window_worker, queue, require, PAST, PAST_SHA, ROUNDS


SEEDS = {'baseline-a': (857, 857), 'baseline-b': (859, 859)}
TREATMENT = {'baseline-a': 1, 'baseline-b': 0}
EXE = '.neural/progress-e552'
SIM = 'a0073a296c37c232f1de6f000cc1c7f391c1561665a110ab1f84ef765a3068f1'
PARENTS = {
    'baseline-a': '2d971bfa6b7f98d11de7960f8dfe92367834a7c0d36459ed79dae7a7581f8014',
    'baseline-b': '270f3d180f0bf27e6dba90b1f92fe7966660c5dbb330508b40f7f335ecfcc2bb',
}
SCRIPTS = warm.SCRIPTS | {
    'span_parents.py': '3e847dffeb22e49aa1b73f6a18d75019c0aaf0d448fe8b1ee0c29479ed4525fb',
    'native.py': '8dee6ced9bccefb2bcb29e04857957039832148b4a19afe12feda32b003a7a0c',
    'warm_rate.py': 'be13b9030c65acc113340dbb47f49bd07663d4577a2dc8fa81882ae54c77325b',
    'runner_baseline.py': '35615d24162067b0b4937a573425f200a0b29200a3a44861430f0aea564b08ef',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('baseline-a', '845d181fa20d26cc6b9340e1e60e90a2ba65f6f97cd1b220990ef694a55dbc83'),
    ('baseline-b', 'd9d3c2bd9e297f948be9c58bb204d81825384568dbf982e3a84618216fa251e4'),
) for i in (0, 1)}


def job(argv):
    with patch.object(warm, 'SEEDS', SEEDS):
        request = warm.job(argv)
    require(argv[-1] == '--smoke' or argv[-1] == EXE, 'Wrong baseline simulator')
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
                    and timer['warm_rate']['lagged'] is enabled, 'Wrong baseline settings')
            adapter.verify(timer['baseline_adjustment'], enabled, log[-4]['decisions'])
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
