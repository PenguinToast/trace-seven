"""E513. Keep the same opportunities and critic while extending Runner actor credit."""
from hashlib import sha256
import os
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_tail as pair
from queue_tail import ROUNDS, driver, encode, queue, require, window_worker


SEEDS = {'trace-a': (719, 719), 'trace-b': (727, 727)}
TREATMENT = {'trace-a': 1, 'trace-b': 0}
EXE = '.neural/progress-e511'
SIM = 'ee83e621872a4051d78a44fffc0a040d78395d23290bd6ee63da427dae4d65ee'
SCRIPTS = driver.SCRIPTS | {
    'runner_trace.py': '91e8521f3e9d6250ff59708b480e15543a7e74f69973f0f8a71e11c5117325dd',
    'native.py': '8af95e230aa1b39d79ac459135125d79d5da25063db76a3055d5572ff7083060',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('trace-a', '44d0ca85baaeab8ba93062da1d6669ddf256bc8bdc2082dede64615b0cbc5358'),
    ('trace-b', '576c8678e8ac703b32139aa04c3546340cd6be9cc36e056316e852d165d975cc'),
) for i in (0, 1)}


def job(argv):
    with patch.object(driver, 'SEEDS', SEEDS):
        return driver.job(argv)


def child(folder, slot):
    info = queue.read(folder/'run.json')
    script = Path(info['script'])
    lane = Path(info['commands'][slot][1])
    root = lane.parent
    request = job([script.with_name('native_trial.py').as_posix(), *queue.read(root/'queue.json')['args']])
    require(lane == Path(request['args'][1])/f'lane{slot}' and script.name == 'native.py'
            and sha256(encode(request)).hexdigest() == os.environ['TRACE7_WINDOW_JOB_SHA256']
            and all(queue.digest(script.with_name(k)) == v for k, v in SCRIPTS.items()),
            'Changed trace job or child code')
    enabled = TREATMENT[root.name] == slot
    sys.path.insert(0, str(script.resolve(strict=True).parent))
    import runner_trace
    require(Path(runner_trace.__file__).resolve() == script.with_name('runner_trace.py').resolve()
            and runner_trace.ENABLED is None, 'Unexpected actor credit module')
    for i in range(info['starts'][slot]):
        log = queue.read(lane/f'{i:04d}.ready.json')['log']
        update, = (r for r in log if 'iteration' in r)
        runner_trace.check(update, enabled)
    with patch.object(runner_trace, 'ENABLED', enabled):
        return window_worker.child(folder, slot)


def main(argv):
    # Reuse only the matched job setup. The children enter this file directly.
    with patch.multiple(pair, __file__=__file__, SEEDS=SEEDS, EXE=EXE, SIM=SIM,
                        SCRIPTS=SCRIPTS, WORKLOADS=WORKLOADS):
        pair.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
