"""E599. Two cuts of the same complete seat histories. One campaign per GPU."""
from contextlib import contextmanager
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_warm as warm
from queue_warm import driver, window_worker, queue, require, PAST, PAST_SHA, ROUNDS


SEEDS = {'tiling-a': (863, 863), 'tiling-b': (877, 877)}
TREATMENT = {'tiling-a': 1, 'tiling-b': 0}
EXE = '.neural/progress-e599'
SIM = 'a26e6fdaa47acd99048f11a357eb47feb1f12327013eef97a1bfa9a88eda4ac9'
PARENTS = {
    'tiling-a': '2d971bfa6b7f98d11de7960f8dfe92367834a7c0d36459ed79dae7a7581f8014',
    'tiling-b': '270f3d180f0bf27e6dba90b1f92fe7966660c5dbb330508b40f7f335ecfcc2bb',
}
SCRIPTS = warm.SCRIPTS | {
    'span_parents.py': '3e847dffeb22e49aa1b73f6a18d75019c0aaf0d448fe8b1ee0c29479ed4525fb',
    'native.py': 'fe3f9f8cc12c4e4730fa59b26bc20da8bc719d234c628f79da1e63042274ddaf',
    'warm_rate.py': 'e7e67be173d81441662d473b522987fe37577f8c7ecbcfda7dce0ad95b1a3af1',
    'end_tiling.py': '90f7da648cfed3b6c3102adff1a5f90c43619164dd07e0cfc4827964b409acb1',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('tiling-a', '09d5af9a4753e3b1e4ae90fde0a6f4e43a190331beb842fe553f1a61f6f0be71'),
    ('tiling-b', '5a6570645637ce094ea52507f2cfecb705120ed5bda9b1b0567bedbb6dc8fd39'),
) for i in (0, 1)}


def job(argv):
    with patch.object(warm, 'SEEDS', SEEDS):
        request = warm.job(argv)
    require(argv[-1] in ('--smoke', EXE), 'Wrong tiling simulator')
    return request


@contextmanager
def worker():
    prefix = warm._prefix

    def verified(adapter, lane, count, smoke):
        steps = prefix(adapter, lane, count, smoke)
        shifted = lane.name == 'lane'+str(TREATMENT[lane.parent.name])
        for i in range(count):
            log = queue.read(lane/f'{i:04d}.ready.json')['log']
            timer = log[-1]
            record = timer['tiling']
            require(timer['effective_entropy'] == timer['warm_rate']['entropy'] == .003
                    and timer['warm_rate']['shifted'] is shifted, 'Wrong tiling settings')
            adapter.verify(record, shifted, timer['ordered_ppo']['observations'])
            require(record['sequences'] == 2*log[-4]['games'] and all(
                p['ppo']['padding']['steps']['allocated'] == 16*record['blocks'] for p in log[-3:-1]),
                'Incorrect PPO block count')
        return steps

    with (patch.multiple(warm, __file__=__file__, SEEDS=SEEDS, SCRIPTS=SCRIPTS, PARENTS=PARENTS,
                         TREATMENT=dict.fromkeys(SEEDS), WORKLOADS=WORKLOADS, _prefix=verified),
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
        with worker():
            warm.child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
