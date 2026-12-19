"""E521. Change only the order of complete optimizer minibatches."""
from hashlib import sha256
import os
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_tail as pair
from queue_tail import ROUNDS, driver, encode, queue, require, window_worker


SEEDS = {'order-a': (733, 733), 'order-b': (739, 739)}
TREATMENT = {'order-a': 1, 'order-b': 0}
EXE = '.neural/progress-e518'
SIM = 'a3861f7f9bbaf5ce5607b334a67c3d0e15d52ad61cd80d9fc9509492a96a90ae'
SCRIPTS = driver.SCRIPTS | {
    'order_overlay.py': '3a201f6494df08a3357cb195676a4cd6aa67bf6416b0fc787a6ab80e4a3064d7',
    'seat_order.py': '8c115baaa6fc2f734726ec187a3f526cde01b8ef546bf665c9833a58ea877e1d',
    'learning.py': '9046ad674315f146b571ff20050564233dd230b34133e990ce3d44138acdff34',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('order-a', 'd31b254cbd76f58eac8bb0a4ef1bdcc74b642b71fde5cc76d62eac977eae3761'),
    ('order-b', 'b884e0475e9fe3a956553a7da49dfe450d3917de09d6f1bb530b8c4a2c57672d'),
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
            'Changed order job or child code')
    enabled = TREATMENT[root.name] == slot
    sys.path.insert(0, str(script.resolve(strict=True).parent))
    import order_overlay
    require(Path(order_overlay.__file__).resolve() == script.with_name('order_overlay.py').resolve()
            and order_overlay.ENABLED is None, 'Unexpected batch order module')
    for i in range(info['starts'][slot]):
        log = queue.read(lane/f'{i:04d}.ready.json')['log']
        order_overlay.check(log, enabled)
    with patch.object(order_overlay, 'ENABLED', enabled):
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
