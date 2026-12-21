"""Controller-only, single-writer recovery points for compressed job outputs.

The caller builds and validates the tar contents. This layer transports opaque
bytes and never extracts files or follows paths supplied by object storage.
"""
from collections import deque
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing, contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import sys
import tempfile
import time

from checkpoint_archive import MAX_BYTES, _code, _copy


@contextmanager
def _body(response):
    """Route interrupted SDK reads through the controller's bounded retry.

    Recognize only real botocore streaming errors while consuming an R2
    response. Never retry a failed integrity check as a network outage.
    The original writer owns the journal and starts a clean stage on retry.
    """
    try:
        with closing(response['Body']) as stream:
            yield stream
    except Exception as exc:
        sdk = sys.modules.get('botocore.exceptions')
        if any(type(exc) is getattr(sdk, name, None) for name in
               ('IncompleteReadError', 'ResponseStreamingError', 'ReadTimeoutError')):
            raise ConnectionError('Interrupted R2 readback') from exc
        raise


def _publish_replacement(staged, path, source, previous):
    """Windows may deny an atomic rename while a reader holds the old archive.

    Never unlink the old generation. Revalidate both files after every wait.
    A persistent failure leaves the R2 marker available for same-step retry.
    """
    for delay in (.05, .10, .20, .40, .80, 1., 1., 1., 1., 1., 0.):
        for item, expected in ((path, previous), (staged, source)):
            current = item.lstat()
            if (not os.path.samestat(expected, current) or expected.st_size != current.st_size
                    or expected.st_mtime_ns != current.st_mtime_ns):
                raise ValueError('Local snapshot changed during publication')
        try:
            os.replace(staged, path)
            return
        except PermissionError as exc:
            if not delay or getattr(exc, 'winerror', None) not in (5, 32, 33):
                raise
            time.sleep(delay)


def _step(value):
    if type(value) is not int or not 1 <= value < 10**12:
        raise ValueError('Expected a positive snapshot number')
    return f'{value:012d}'


def _digest(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value)


def _encode(record):
    return json.dumps(record, sort_keys=True, separators=(',', ':')).encode()


_PART = 8 << 20
_PARALLEL_MIN = 256 << 20


def _ranges(client, bucket, key, record, target):
    """Read the whole object in order with at most four outstanding ranges.

    Only the operator writes to the staging file. The ETag is a generation
    fence, never the integrity check. Discard the stage on any exception.
    """
    size = record['size']
    head = client.head_object(Bucket=bucket, Key=key)
    etag = head.get('ETag')
    if not etag or head.get('ContentLength') != size:
        raise ValueError('Missing or changed R2 snapshot')

    def part(offset):
        stop = min(offset + _PART, size)
        span = f'{offset}-{stop-1}'
        response = client.get_object(Bucket=bucket, Key=key, Range='bytes='+span, IfMatch=etag)
        with _body(response) as body:
            if (response.get('ContentRange') != f'bytes {span}/{size}' or response.get('ETag') != etag
                    or response.get('ContentLength') != stop-offset):
                raise ValueError('Unexpected R2 snapshot range')
            chunk = body.read(stop-offset)
            if len(chunk) != stop-offset or body.read(1):
                raise ValueError('Wrong snapshot range length')
            return chunk

    digest = sha256()
    offsets = iter(range(0, size, _PART))
    with ThreadPoolExecutor(max_workers=4) as pool:
        pending = deque()
        for _ in range(4):
            if (offset := next(offsets, None)) is not None:
                pending.append(pool.submit(part, offset))
        while pending:
            data = pending.popleft().result()
            digest.update(data)
            if target is not None and target.write(data) != len(data):
                raise OSError('Incomplete local staging write')
            del data
            if (offset := next(offsets, None)) is not None:
                pending.append(pool.submit(part, offset))
    if digest.hexdigest() != record['sha256']:
        raise ValueError('Snapshot SHA-256 mismatch')
    return etag


class QueueArchive:
    """The store supplies an already scoped private client, bucket and run."""

    def __init__(self, store, job, plan_sha256):
        suffix = '/scratch/v1/'
        if (not store.root.endswith(suffix) or not _digest(plan_sha256)
                or not re.fullmatch(r'[a-zA-Z0-9][a-zA-Z0-9._-]{0,127}', job)):
            raise ValueError('Unsafe queue archive scope')
        base = store.root.removesuffix(suffix)
        self.root = f'{base}/jobs/v1/{job}/{plan_sha256}/'
        if len(self.root) > 920:
            raise ValueError('Queue prefix too long')
        self.client, self.bucket = store.client, store.bucket
        self.scope = dict(version=1, run=store.run, job=job, plan_sha256=plan_sha256)

    def _put(self, key, body, size):
        try:
            self.client.put_object(Bucket=self.bucket, Key=key, Body=body, ContentLength=size, IfNoneMatch='*')
        except Exception as exc:
            # Read back both new objects and conditional-write retries.
            if _code(exc) not in ('PreconditionFailed', '412'):
                raise

    def _key(self, step):
        return self.root + 'complete/' + _step(step) + '.json'

    def _payload(self, record):
        # Scope by step too: equal bytes at different steps retire independently.
        return self.root + 'data/' + _step(record['step']) + '/' + record['sha256'] + '.tar.gz'

    def _marker(self, step):
        response = self.client.get_object(Bucket=self.bucket, Key=self._key(step))
        with _body(response) as body:
            raw = body.read(4097)
        if len(raw) > 4096:
            raise ValueError('Oversized queue marker')
        item = json.loads(raw)
        if (not isinstance(item, dict) or type(item.get('complete')) is not bool
                or not _digest(item.get('sha256')) or type(item.get('size')) is not int
                or not 0 < item['size'] <= MAX_BYTES or not isinstance(item.get('etag'), str)):
            raise ValueError('Invalid queue marker')
        expected = dict(self.scope, step=step, **{k: item[k] for k in ('complete', 'sha256', 'size', 'etag')})
        if raw != _encode(expected):
            raise ValueError('Wrong queue marker scope or snapshot')
        return expected

    def _records(self):
        prefix = self.root + 'complete/'
        args = dict(Bucket=self.bucket, Prefix=prefix)
        steps, seen = set(), set()
        while True:
            page = self.client.list_objects_v2(**args)
            for obj in page.get('Contents', []):
                key = obj['Key']
                if not key.startswith(prefix) or not re.fullmatch(r'[0-9]{12}\.json', key[len(prefix):]):
                    raise ValueError('Unexpected queue marker key')
                step = int(key[len(prefix):-5])
                if not step or step in steps:
                    raise ValueError('Invalid or duplicate queue marker')
                steps.add(step)
            if not page.get('IsTruncated'):
                break
            token = page['NextContinuationToken']
            if not token or token in seen:
                raise ValueError('Invalid queue listing continuation')
            seen.add(token)
            args['ContinuationToken'] = token
        records = [self._marker(step) for step in sorted(steps)]
        if any(item['complete'] for item in records[:-1]):
            raise ValueError('Unexpected snapshot after job completion')
        return records

    def _read(self, record, target=None):
        if record['size'] >= _PARALLEL_MIN and os.getenv('TRACE7_R2_PARALLEL_READ') == '1':
            return _ranges(self.client, self.bucket, self._payload(record), record, target)
        response = self.client.get_object(Bucket=self.bucket, Key=self._payload(record))
        with _body(response) as body:
            if _copy(body, target, record['size']) != {k: record[k] for k in ('size', 'sha256')}:
                raise ValueError('Snapshot SHA-256 or size mismatch')
        return response.get('ETag') or ''

    def _prune(self, records):
        if len(records) <= 3:
            return
        # The newest snapshot just passed a full SHA-256 readback. Confirm
        # the other two still identify the objects previously verified. ETags
        # are change detectors only. Unidentified objects require a full GET.
        for item in records[-3:-1]:
            if item['etag']:
                head = self.client.head_object(Bucket=self.bucket, Key=self._payload(item))
                if head.get('ETag') == item['etag'] and head.get('ContentLength') == item['size']:
                    continue
            self._read(item)
        for item in records[:-3]:
            # Keep the marker until last so interrupted cleanup can retry an
            # idempotent DELETE. No listing or sweeping of orphan payloads.
            self.client.delete_object(Bucket=self.bucket, Key=self._payload(item))
            self.client.delete_object(Bucket=self.bucket, Key=self._key(item['step']))

    @staticmethod
    def _summary(record):
        return {k: record[k] for k in ('step', 'complete', 'sha256')}

    def publish(self, step, path, complete):
        """Commit an increasing snapshot or retry the identical latest one."""
        _step(step)
        path = Path(path)
        if (type(complete) is not bool or not path.name.endswith('.tar.gz')
                or path.is_symlink() or not path.is_file()):
            raise ValueError('Expected a finalized .tar.gz and boolean completion flag')
        records = self._records()
        latest = records[-1] if records else None
        retry = latest and latest['step'] == step
        if latest and not retry and (latest['complete'] or step < latest['step']):
            raise ValueError('Cannot rewind or extend a completed job')
        with tempfile.TemporaryFile(dir=path.parent) as stage:
            before = path.stat()
            with path.open('rb') as source:
                metadata = _copy(source, stage)
            after = path.stat()
            if (not os.path.samestat(before, after) or before.st_mtime_ns != after.st_mtime_ns
                    or before.st_size != after.st_size or after.st_size != metadata['size']):
                raise ValueError('Local snapshot changed during staging')
            record = dict(self.scope, step=step, complete=complete, **metadata)
            if retry:
                if dict(record, etag=latest['etag']) != latest:
                    raise ValueError('Cannot replace a published snapshot')
            else:
                stage.seek(0)
                self._put(self._payload(record), stage, metadata['size'])
        record['etag'] = self._read(record)
        return self._commit(records, record, retry)

    def _commit(self, records, record, retry):
        step = record['step']
        if not retry:
            raw = _encode(record)
            self._put(self._key(step), raw, len(raw))
            if self._marker(step) != record:
                raise ValueError('Queue marker readback mismatch')
            records.append(record)
        self._prune(records)
        return self._summary(record)

    def accept_external(self, step, path, complete, size, digest, validate):
        """Verify a direct payload upload and install the local copy after publication.

        The single writer can retry the same step even if the marker reached
        storage before a crash or a failed local replace. The validator must
        inspect the staged archive read-only and raise on invalid contents.
        """
        _step(step)
        path = Path(path)
        if (type(complete) is not bool or type(size) is not int or not 0 < size <= MAX_BYTES
                or not _digest(digest) or not callable(validate) or not path.name.endswith('.tar.gz')
                or path.is_symlink() or os.path.lexists(path) and not path.is_file()):
            raise ValueError('Invalid external snapshot or destination')
        previous = path.stat() if path.exists() else None
        records = self._records()
        latest = records[-1] if records else None
        record = dict(self.scope, step=step, complete=complete, size=size, sha256=digest)
        retry = latest and latest['step'] == step
        if retry:
            if dict(record, etag=latest['etag']) != latest:
                raise ValueError('Cannot replace a published snapshot')
        elif latest and (latest['complete'] or step < latest['step']):
            raise ValueError('Cannot rewind or extend a completed job')
        with tempfile.TemporaryDirectory(dir=path.parent) as folder:
            staged = Path(folder) / 'snapshot.tar.gz'
            with staged.open('xb') as stream:
                record['etag'] = self._read(record, stream)
                stream.flush()
                os.fsync(stream.fileno())
            before = staged.stat()
            validate(staged)
            after = staged.lstat()
            if (not os.path.samestat(before, after) or before.st_mtime_ns != after.st_mtime_ns
                    or after.st_size != size):
                raise ValueError('Staged snapshot changed during validation')
            result = self._commit(records, record, retry)
            if previous is None:
                # Refuse to overwrite a destination created while we waited.
                if os.name == 'nt':
                    os.rename(staged, path)
                else:
                    os.link(staged, path)
            else:
                _publish_replacement(staged, path, after, previous)
        return result

    def restore(self, path):
        """Verify the newest committed payload before exposing a fresh file."""
        records = self._records()
        if not records:
            return None
        record = records[-1]
        path = Path(path)
        if not path.name.endswith('.tar.gz') or os.path.lexists(path):
            raise ValueError('Expected a fresh .tar.gz destination')
        with tempfile.TemporaryDirectory(dir=path.parent) as folder:
            staged = Path(folder) / 'snapshot.tar.gz'
            with staged.open('xb') as stream:
                self._read(record, stream)
                stream.flush()
                os.fsync(stream.fileno())
            # Publish without overwriting even if the path just appeared.
            if os.name == 'nt':
                os.rename(staged, path)
            else:
                os.link(staged, path)
        return self._summary(record)
