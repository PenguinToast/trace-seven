"""E465. Run a paired credit experiment with the E455 chance and recovery protocol."""
from hashlib import sha256
import os
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_tail as pair
from queue_tail import EXE, ROUNDS, SIM, driver, encode, queue, require, window_worker


SEEDS = {'mix-a': (659, 659), 'mix-b': (661, 661)}
TREATMENT = {'mix-a': 1, 'mix-b': 0}
SCRIPTS = driver.SCRIPTS | {
    'actor_mix.py': '7d910cb1414a3e8dd87d6a47601c03b7b1fce59a8fb74822d3160b04a6ab83a5',
    'native.py': '15d2b257648885ac6ce7f309f4ed4b0fc5f92f706cbbf8203bdf8be84463bf5e',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('mix-a', '78b3f97b36e1d40073af90d1344be8cef111d355b75622e981e45e7a0adf4d20'),
    ('mix-b', '301a9f267252bb5b0dadd8a6e3757f522b46de18ceff51bf66ba53994e2cb8f2'),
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
            'Changed mix job or child code')
    enabled = TREATMENT[root.name] == slot
    sys.path.insert(0, str(script.resolve(strict=True).parent))
    import actor_mix
    require(Path(actor_mix.__file__).resolve() == script.with_name('actor_mix.py').resolve()
            and actor_mix.ENABLED is None, 'Unexpected actor credit module')
    for i in range(info['starts'][slot]):
        log = queue.read(lane/f'{i:04d}.ready.json')['log']
        update, = (r for r in log if 'iteration' in r)
        actor_mix.check(update, enabled)
    with patch.object(actor_mix, 'ENABLED', enabled):
        return window_worker.child(folder, slot)


def main(argv):
    # Reuse only the matched job setup. The children enter this file directly.
    with patch.multiple(pair, __file__=__file__, SEEDS=SEEDS, SCRIPTS=SCRIPTS, WORKLOADS=WORKLOADS):
        pair.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
