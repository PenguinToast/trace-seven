"""E372. Run E348's two independent learners with or without phase overlap.

Use the E348 command with --cycle serial or --cycle overlap after --duplex.
Both processes start together. The queue and checkpoint identities retain
the original arguments. The separate cycle.json pins the gate on recovery.
"""
from pathlib import Path
import os
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_worker as worker
import queue_duplex as driver

MODES = ('serial', 'overlap')
ENV = 'TRACE7_DUPLEX_CYCLE'


class _SavedGate(worker._Gate):
    def wait(self, key):
        # Prefix validation and learning already have the correct barriers.
        # A failed save never signals this gate.
        if key.startswith('collected-'):
            key = 'saved-' + key[len('collected-'):]
        return super().wait(key)


def _bound(root, mode):
    path = root/'cycle.json'
    if (mode not in MODES or path.is_symlink() or not path.is_file()
            or driver.queue.read(path) != {'cycle': mode}):
        raise ValueError('Missing or changed scheduling cycle')


def _child(folder, slot):
    info = driver.queue.read(folder/'run.json')
    root = Path(info['commands'][slot][1]).parent
    mode = os.environ.get(ENV)
    if (info['serial'] is not False or root.parent != Path('.neural') or root.name not in driver.SEEDS
            or root.resolve() != Path.cwd()/root or driver.queue.digest(info['script']) != driver.WORKER):
        raise ValueError('Expected a pinned concurrent duplex child')
    _bound(root, mode)
    with patch.object(worker, '_Gate', _SavedGate if mode == 'serial' else worker._Gate):
        worker._child(folder, slot)


def _check_clock(clock, mode):
    if clock['mode'] != 'overlap':
        raise ValueError('Both cycle processes must launch together')
    if mode == 'serial':
        # E348 already checks complete phase order and consecutive indices.
        # A resumed segment may start at either slot, or have no work left.
        events = [e for run in clock['runs'] for e in run['events']]
        starts = {e['index']: e['clock'] for e in events if e['event'] == 'rollout'}
        saves = {e['index']: e['clock'] for e in events if e['event'] == 'saved'}
        if (clock['overlap_s'] != 0 or starts.keys() != saves.keys()
                or any(saves[i-1] > starts[i] for i in sorted(starts)[1:])):
            raise ValueError('Overlapping serial cycle')


def main(argv):
    if len(argv) == 2 and argv[1] in ('0', '1'):
        return _child(Path(argv[0]), int(argv[1]))
    if (len(argv) not in (9, 10) or argv[2:4] != ['--duplex', '--cycle'] or argv[4] not in MODES
            or argv.count('--smoke') != len(argv)-9):
        raise ValueError('Expected --duplex --cycle serial|overlap')
    rest = [arg for arg in argv[5:] if arg != '--smoke']
    if len(rest) != 4 or rest[::2] != ['--scratch', '--exe'] or any(s.startswith('-') for s in rest[1::2]):
        raise ValueError('Expected E348 inputs and optional --smoke')
    root, mode = Path(argv[1]), argv[4]
    if root.parent != Path('.neural') or root.name not in driver.SEEDS or root.resolve() != Path.cwd()/root:
        raise ValueError('Expected a checkout-local duplex directory')
    if root.exists() and any(root.iterdir()):
        _bound(root, mode)

    receipt = driver.queue.receipt

    def record(path, row):
        if path == root/'queue.json':
            # The E348 creator emits this once, only for a fresh empty root.
            receipt(path, row)
            receipt(root/'cycle.json', dict(cycle=mode))
            return
        if path == root/'study.json':
            _bound(root, mode)
            _check_clock(row['clock'], mode)
        receipt(path, row)

    with (patch.object(driver.queue, 'receipt', record), patch.object(worker, '__file__', __file__),
          patch.dict(os.environ, {ENV: mode})):
        driver.main(argv[:3] + argv[5:])


if __name__ == '__main__':
    main(sys.argv[1:])
