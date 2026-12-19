"""Operator-only limits for staged SSH file traffic and the private R2 bucket."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import tempfile
from threading import Lock
import time


DAY_NS = 86_400 * 10**9
ARCHIVE_LIMIT = 1_000_000_000_000
MAX_PAGES = 100
_lock = Lock()


@contextmanager
def _ledger_lock(path):
    """Serialize the short read-modify-replace even across operator processes.

    A separate inode survives replacing the JSON. Close releases an OS lock
    after exceptions and process exits. Never hold this across a transfer.
    """
    lock = path.with_suffix('.lock')
    with _lock:
        if lock.is_symlink():
            raise RuntimeError('Unsafe transfer lock')
        with lock.open('a+b') as guard:
            if os.name == 'nt':
                import msvcrt
                guard.seek(0)
                msvcrt.locking(guard.fileno(), msvcrt.LK_LOCK, 1)
            else:
                import fcntl
                fcntl.flock(guard, fcntl.LOCK_EX)
            yield


class TransferBudget:
    """Charge each planned upload/download before starting it, including retries.

    The original lease receipt stays in place across controller handoffs. Never
    refund a failed transfer, since an unknown number of bytes may have moved.
    """

    def __init__(self, receipt: Path, max_bytes=100_000_000_000):
        if type(max_bytes) is not int or max_bytes <= 0:
            raise ValueError('Expected a positive transfer limit')
        self.path = receipt.with_suffix('.traffic.json')
        self.max_bytes = max_bytes
        with _ledger_lock(self.path):
            try:
                self.path.lstat()
            except FileNotFoundError:
                self._save([])

    def _save(self, entries):
        save_ledger(self.path, entries)

    def reserve(self, size):
        """Persist the reservation and return total bytes charged in the last 24h."""
        if type(size) is not int or size < 0:
            raise ValueError('Expected a nonnegative transfer size')
        with _ledger_lock(self.path):
            if self.path.is_symlink() or not self.path.is_file():
                raise RuntimeError('Missing or unsafe transfer ledger')
            entries = json.loads(self.path.read_bytes())
            now = time.time_ns()
            if not isinstance(entries, list) or any(
                not isinstance(e, list) or len(e) != 2 or
                type(e[0]) is not int or not 0 < e[0] <= now or
                type(e[1]) is not int or e[1] <= 0 for e in entries
            ):
                raise RuntimeError('Invalid transfer ledger or clock moved backwards')
            active = [e for e in entries if e[0] > now - DAY_NS]
            total = sum(n for _, n in active) + size
            self._book(active, now, size, total)
            return total

    def _book(self, active, now, size, total):
        if total > self.max_bytes:
            raise RuntimeError('Rolling 24-hour SSH transfer budget exhausted')
        if size:
            active.append([now, size])
            self._save(active)


def save_ledger(path, entries):
    stage = tempfile.NamedTemporaryFile('w', dir=path.parent, delete=False)
    try:
        with stage:
            json.dump(entries, stage, separators=(',', ':'))
            stage.flush()
            os.fsync(stage.fileno())
        os.replace(stage.name, path)
    finally:
        Path(stage.name).unlink(missing_ok=True)


def check_archive_usage(store):
    """Count all objects in the dedicated bucket, including orphan payloads."""
    args = dict(Bucket=store.bucket, MaxKeys=1000)
    total = 0
    tokens = set()
    for _ in range(MAX_PAGES):
        page = store.client.list_objects_v2(**args)
        entries = page.get('Contents', [])
        count = page.get('KeyCount', len(entries))
        if (not isinstance(entries, list) or type(count) is not int or count != len(entries)
                or count > args['MaxKeys'] or type(page.get('IsTruncated')) is not bool):
            raise RuntimeError('Invalid checkpoint bucket listing')
        for item in entries:
            size = item.get('Size')
            if type(size) is not int or size < 0:
                raise RuntimeError('Invalid checkpoint object size')
            total += size
            if total >= ARCHIVE_LIMIT:
                raise RuntimeError('Checkpoint bucket storage limit reached')
        if not page['IsTruncated']:
            return total
        token = page.get('NextContinuationToken')
        if not isinstance(token, str) or not token or token in tokens:
            raise RuntimeError('Incomplete checkpoint bucket listing')
        tokens.add(token)
        args['ContinuationToken'] = token
    raise RuntimeError('Checkpoint bucket listing exceeded page limit')
