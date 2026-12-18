"""Operator-side outbox for immutable snapshots. No credentials or transport here.

Use one UploadQueue per journal directory. Opening it resumes unpublished items.
dispatch(item) must verify and publish idempotently, then return a JSON object.
A crash after publication but before recording its receipt can repeat the call.
Never put signed URLs, credentials or other temporary grants in items or receipts.
Keep staged bytes immutable and available until the returned future succeeds.
"""
from concurrent.futures import Future, ThreadPoolExecutor
from dataclasses import asdict, dataclass
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import re
import tempfile
import threading
import time


@dataclass(frozen=True)
class Item:
    plan: str
    job: str
    step: int
    slot: int
    name: str
    size: int
    digest: str
    terminal: bool
    metadata: dict | None = None

    def __post_init__(self):
        if (not all(isinstance(s, str) and re.fullmatch('[a-f0-9]{64}', s)
                    for s in (self.plan, self.digest))
                or not isinstance(self.job, str) or not re.fullmatch('[a-z0-9-]+', self.job)
                or type(self.step) is not int or not 0 < self.step < 10**12
                or type(self.slot) is not int or self.slot not in (0, 1)
                or not isinstance(self.name, str)
                or not re.fullmatch(r'[a-zA-Z0-9_][a-zA-Z0-9_.-]{0,254}', self.name)
                or self.name.endswith('.') or re.fullmatch(r'CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9]',
                                                             self.name.split('.')[0], re.I)
                or type(self.size) is not int or self.size <= 0
                or type(self.terminal) is not bool
                or self.metadata is not None and not isinstance(self.metadata, dict)):
            raise ValueError('Invalid snapshot item')

    @property
    def key(self):
        return self.plan, self.job, self.step


class UploadFailed(RuntimeError):
    """One job stopped. Its unsent items remain in the journal for recovery."""


def _encode(value):
    return json.dumps(value, allow_nan=False, sort_keys=True, separators=(',', ':')).encode()


def _claim(folder):
    # A process crash releases the lock. Never delete/replace this inode.
    lock = (folder / 'uploads.lock').open('a+b')
    try:
        if os.name == 'nt':
            import msvcrt
            lock.seek(0)
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError as exc:
        lock.close()
        raise RuntimeError('Cannot claim snapshot journal') from exc
    return lock


def _write(path, rows):
    data = _encode(dict(version=1, rows=rows, sha256=sha256(_encode(rows)).hexdigest()))
    temp = tempfile.NamedTemporaryFile(dir=path.parent, delete=False)
    try:
        with temp:
            temp.write(data)
            temp.flush()
            os.fsync(temp.fileno())
        os.replace(temp.name, path)
        if os.name != 'nt':
            fd = os.open(path.parent, os.O_RDONLY)
            try:
                os.fsync(fd)
            finally:
                os.close(fd)
    finally:
        Path(temp.name).unlink(missing_ok=True)


class UploadQueue:
    """Bound unacknowledged bytes/items, including running calls, across both lanes.

    Dispatches for one (plan, job) are serialized. An exhausted failure blocks
    its successors and new submissions but lets other admitted jobs finish.
    Only dispatch errors are retryable. Never retry a local journal error here.
    """

    def __init__(self, folder, dispatch, *, workers=2, max_jobs=4, max_bytes=4 * 1024**3,
                 retries=2, retry_delay=1., retryable=None):
        if (not all(type(n) is int and n > 0 for n in (workers, max_jobs, max_bytes))
                or type(retries) is not int or retries < 0
                or not math.isfinite(retry_delay) or retry_delay < 0
                or not callable(dispatch) or retryable is not None and not callable(retryable)):
            raise ValueError('Invalid upload queue options')
        self._dispatch, self._retries, self._delay = dispatch, retries, retry_delay
        self._retryable = retryable or (lambda exc: isinstance(exc, OSError))
        self._max_jobs, self._max_bytes = max_jobs, max_bytes
        self._condition = threading.Condition()
        self._rows, self._futures, self._jobs = {}, {}, {}
        self._error = None
        self._closed = False
        folder = Path(folder)
        folder.mkdir(parents=True, exist_ok=True)
        self._path = folder / 'uploads.json'
        self._lock = _claim(folder)
        try:
            if self._path.is_symlink():
                raise ValueError('Unsafe snapshot journal')
            if self._path.exists():
                data = json.loads(self._path.read_bytes())
                rows = data['rows']
                if (data['version'] != 1 or not isinstance(rows, list)
                        or sha256(_encode(rows)).hexdigest() != data['sha256']):
                    raise ValueError('Invalid snapshot journal')
                for row in rows:
                    self._insert(Item(**row['item']), row['record'])
            if self.pending_bytes > max_bytes or sum(map(len, self._jobs.values())) > max_jobs:
                raise ValueError('Existing snapshot backlog exceeds limits')
            self._pool = ThreadPoolExecutor(max_workers=workers, thread_name_prefix='snapshot')
            with self._condition:
                for job in self._jobs:
                    self._pool.submit(self._run, job)
        except BaseException:
            if hasattr(self, '_pool'):
                self._pool.shutdown()
            self._lock.close()
            raise

    def _insert(self, item, record):
        key = item.key
        job = key[:2]
        for prior, row in self._rows.items():
            p = row['item']
            if (prior[:2] == job and (prior[2] >= item.step or p['terminal'] or p['slot'] != item.slot)
                    or prior[0] == item.plan and p['slot'] == item.slot and p['name'] == item.name):
                raise ValueError('Conflicting snapshot order, slot or filename')
        future = Future()
        if record is None:
            self._jobs.setdefault(job, []).append(key)
            # A caller cannot cancel a durable upload through its notification.
            future.set_running_or_notify_cancel()
        elif isinstance(record, dict) and job not in self._jobs:
            future.set_result(json.loads(_encode(record)))
        else:
            raise ValueError('Invalid or out-of-order receipt')
        self._rows[key] = dict(item=json.loads(_encode(asdict(item))), record=record)
        self._futures[key] = future
        return future

    def items(self):
        with self._condition:
            return [Item(**json.loads(_encode(r['item']))) for r in self._rows.values()]

    def room_for_intermediate(self):
        """Keep at least half the queue available for job completion bursts.

        A hint for optional periodic work only. submit() remains authoritative
        under concurrency. A frozen snapshot can never be silently skipped.
        """
        with self._condition:
            return (2 * sum(map(len, self._jobs.values())) < self._max_jobs
                    and 2 * self.pending_bytes < self._max_bytes)

    @property
    def pending_bytes(self):
        with self._condition:
            return sum(r['item']['size'] for r in self._rows.values() if r['record'] is None)

    def check(self):
        with self._condition:
            if self._error:
                raise self._error

    def submit(self, item, timeout=None):
        """Wait for space, persist before dispatch, then return a receipt future."""
        if not isinstance(item, Item) or item.size > self._max_bytes:
            raise ValueError('Invalid or oversized snapshot')
        item = Item(**json.loads(_encode(asdict(item))))
        deadline = None if timeout is None else time.monotonic() + timeout
        with self._condition:
            while True:
                self.check()
                if self._closed:
                    raise RuntimeError('Upload queue closed')
                if item.key in self._rows:
                    if _encode(self._rows[item.key]['item']) != _encode(asdict(item)):
                        raise ValueError('Changed snapshot for an existing step')
                    return self._futures[item.key]
                if (sum(map(len, self._jobs.values())) < self._max_jobs
                        and self.pending_bytes + item.size <= self._max_bytes):
                    break
                if not self._condition.wait(None if deadline is None else deadline - time.monotonic()):
                    raise TimeoutError('Snapshot backlog limit')
            future = self._insert(item, None)
            job = item.key[:2]
            try:
                _write(self._path, list(self._rows.values()))
            except BaseException as exc:
                # The previous head of this job may still be publishing.
                # A failed append must neither cancel nor replace its receipt.
                del self._rows[item.key], self._futures[item.key]
                self._jobs[job].pop()
                if not self._jobs[job]:
                    del self._jobs[job]
                self._error = UploadFailed('Could not journal snapshot')
                self._error.__cause__ = exc
                self._condition.notify_all()
                raise
            try:
                if len(self._jobs[job]) == 1:
                    self._pool.submit(self._run, job)
            except BaseException as exc:
                self._fail(job, exc)
                raise
            return future

    def _send(self, item):
        for attempt in range(self._retries + 1):
            try:
                result = self._dispatch(Item(**json.loads(_encode(item))))
            except Exception as exc:
                if attempt >= self._retries or not self._retryable(exc):
                    raise
                time.sleep(self._delay)
            else:
                if not isinstance(result, dict):
                    raise ValueError('Expected a JSON receipt')
                return json.loads(_encode(result))

    def _fail(self, job, exc):
        failure = UploadFailed(f'Snapshot job {job} stopped')
        failure.__cause__ = exc
        self._error = self._error or failure
        for key in self._jobs.pop(job):
            self._futures[key].set_exception(failure)
        self._condition.notify_all()

    def _run(self, job):
        while True:
            with self._condition:
                key = self._jobs[job][0]
                row = self._rows[key]
            try:
                record = self._send(row['item'])
                with self._condition:
                    row['record'] = record
                    try:
                        _write(self._path, list(self._rows.values()))
                    except BaseException:
                        row['record'] = None
                        raise
                    self._jobs[job].pop(0)
                    done = not self._jobs[job]
                    if done:
                        del self._jobs[job]
                    self._condition.notify_all()
            except BaseException as exc:
                with self._condition:
                    self._fail(job, exc)
                return
            self._futures[key].set_result(json.loads(_encode(record)))
            if done:
                return

    def drain(self, timeout=None):
        with self._condition:
            if not self._condition.wait_for(lambda: not self._jobs, timeout):
                raise TimeoutError('Uploads still running')
            self.check()
            return {k: json.loads(_encode(r['record'])) for k, r in self._rows.items()}

    def close(self):
        with self._condition:
            self._closed = True
            self._condition.notify_all()
        self._pool.shutdown()
        self._lock.close()
        return self.drain()

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()
