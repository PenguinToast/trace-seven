"""E449 child adapter. Authenticate the original sparse prefix before either rollout."""
from functools import partial
import os
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import checkpoint_window as window
import duplex_worker
import queue_native as queue


def restored(root, pin, job_sha256, *, rounds, mid):
    """Only the initial admission check forbids markers beyond the authenticated prefix."""
    if pin is None:
        window.require(not os.path.lexists(root/'window.json'), 'Unpinned window manifest')
        return None
    record = window.checked(root, pin, rounds=rounds, mid=mid, job_sha256=job_sha256)
    # A final nonterminal snapshot may already contain completed development
    # panels. Their receipts are validated separately when scoring resumes.
    actual = {p.relative_to(root).as_posix() for p in root.rglob('*.ready.json')
              if p.name != 'panel.ready.json'}
    window.require(actual == {k+'.ready.json' for k in record['markers']}, 'Unexpected window markers')
    return record


def child(folder, slot):
    info = queue.read(folder/'run.json')
    root = Path(info['commands'][slot][1]).parent
    pin = os.environ.get('TRACE7_WINDOW_SHA256')
    job = os.environ['TRACE7_WINDOW_JOB_SHA256']
    mid = 1 if info['smoke'] else 16
    record = restored(root, pin, job, rounds=info['rounds'], mid=mid)
    if record is None:
        return duplex_worker._child(folder, slot)
    n = record['count']
    window.require(info['starts'] == [(n+1)//2, n//2], 'Changed window starts')
    # _child calls this inside queue_catalogue's artifact checks and only opens
    # its shared admission barrier after both lanes' evidence has passed.
    resume = partial(window.prefix, pin=pin, mid=mid, job_sha256=job)
    with patch.object(queue, 'prefix', resume):
        return duplex_worker._child(folder, slot)


if __name__ == '__main__':
    child(Path(sys.argv[1]), int(sys.argv[2]))
