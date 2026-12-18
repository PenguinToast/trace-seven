"""Controller-only checkpoint bundles for an injected S3-compatible client.

One controller per run/lineage. A step is the next native iteration, with
zero reserved for the initial model. Never send a client or credentials to
the trainer. No copy is a recovery point until its completion record exists.
"""
from contextlib import closing
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import tempfile


CONTROLS = ('workload.json', 'plan.json')
MAX_BYTES = 4 * 1024**3  # Stay below single-PUT limits. Never start a multipart upload.
CHUNK = 1024**2


def _step(step):
    if type(step) is not int or not 0 <= step < 10**12:
        raise ValueError('Expected nonnegative checkpoint step')
    return f'{step:012d}'


def _names(step):
    _step(step)
    return (*CONTROLS, 'initial.pt' if not step else f'{step - 1:04d}.pt')


def _copy(source, target=None, limit=MAX_BYTES):
    digest = sha256()
    size = 0
    while chunk := source.read(CHUNK):
        size += len(chunk)
        if size > limit:
            raise ValueError('Oversized archive object')
        digest.update(chunk)
        if target is not None:
            target.write(chunk)
    if not size:
        raise ValueError('Empty archive object')
    return dict(size=size, sha256=digest.hexdigest())


def _code(error):
    return getattr(error, 'response', {}).get('Error', {}).get('Code')


class CheckpointArchive:
    """Use a boto3 S3 client with conditional PUT support and a private prefix."""

    def __init__(self, client, bucket, prefix, run, lane):
        if (not re.fullmatch(r'[a-z0-9][a-z0-9.-]{1,61}[a-z0-9]', bucket) or '..' in bucket
                or lane not in ('scratch', 'imitation')
                or not all(re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9._-]{0,127}', part)
                           for part in [*prefix.split('/'), run])):
            raise ValueError('Unsafe checkpoint archive scope')
        self.client, self.bucket = client, bucket
        self.run, self.lane = run, lane
        self.root = f'{prefix}/{run}/{lane}/v1/'
        if len(self.root) > 920:
            raise ValueError('Checkpoint archive prefix too long')

    def _put(self, key, body, size):
        try:
            self.client.put_object(Bucket=self.bucket, Key=key, Body=body,
                                   ContentLength=size, IfNoneMatch='*')
        except Exception as exc:
            # A retry can encounter an existing object. The caller MUST
            # check the entire body even if the service reported success.
            if _code(exc) not in ('PreconditionFailed', '412'):
                raise

    def _read(self, key, expected, target=None):
        response = self.client.get_object(Bucket=self.bucket, Key=key)
        with closing(response['Body']) as body:
            if _copy(body, target, expected['size']) != expected:
                raise ValueError('Checkpoint SHA-256 or size mismatch: ' + key)

    def _manifest(self, step, files):
        if not isinstance(files, dict) or set(files) != set(_names(step)):
            raise ValueError('Expected exactly a checkpoint, workload.json and plan.json')
        for item in files.values():
            if (not isinstance(item, dict) or set(item) != {'size', 'sha256'}
                    or type(item['size']) is not int or not 0 < item['size'] <= MAX_BYTES
                    or not isinstance(item['sha256'], str) or not re.fullmatch('[0-9a-f]{64}', item['sha256'])):
                raise ValueError('Invalid checkpoint file metadata')
        return dict(version=1, run=self.run, lane=self.lane, step=step, files=files)

    @staticmethod
    def _encode(manifest):
        return json.dumps(manifest, sort_keys=True, separators=(',', ':')).encode()

    def _marker(self, step, group='complete'):
        key = self.root + group + '/' + _step(step) + '.json'
        try:
            response = self.client.get_object(Bucket=self.bucket, Key=key)
        except Exception as exc:
            if _code(exc) in ('NoSuchKey', '404'):
                return None
            raise
        with closing(response['Body']) as body:
            raw = body.read(8193)
        if len(raw) > 8192:
            raise ValueError('Oversized checkpoint marker')
        record = json.loads(raw)
        expected = self._manifest(step, record['files'])
        if raw != self._encode(expected):
            raise ValueError('Invalid checkpoint marker: ' + key)
        return expected

    def _commit(self, manifest, group):
        raw = self._encode(manifest)
        key = self.root + group + '/' + _step(manifest['step']) + '.json'
        self._put(key, raw, len(raw))
        if self._marker(manifest['step'], group) != manifest:
            raise ValueError('Checkpoint marker readback failed: ' + key)

    def _steps(self):
        prefix = self.root + 'complete/'
        args = dict(Bucket=self.bucket, Prefix=prefix)
        steps = set()
        while True:
            page = self.client.list_objects_v2(**args)
            for obj in page.get('Contents', []):
                key = obj['Key']
                if not key.startswith(prefix) or not re.fullmatch(r'[0-9]{12}\.json', key[len(prefix):]):
                    raise ValueError('Unexpected checkpoint marker key')
                steps.add(int(key[len(prefix):-5]))
            if not page.get('IsTruncated'):
                break
            token = page['NextContinuationToken']
            if not token or token == args.get('ContinuationToken'):
                raise ValueError('Invalid archive listing continuation')
            args['ContinuationToken'] = token
        if steps and 0 not in steps:
            raise ValueError('Initial checkpoint missing')
        return sorted(steps)

    def _controls(self, manifest):
        if manifest['step']:
            initial = self._marker(0)
            if not initial or any(initial['files'][name] != manifest['files'][name] for name in CONTROLS):
                raise ValueError('Missing or changed initial workload or plan')

    def _data(self, manifest, name):
        step = manifest['step']
        # A replay of an uncommitted iteration can produce different bytes.
        # Only the validated marker selects a payload for recovery or cleanup.
        if step and name.endswith('.pt'):
            name = manifest['files'][name]['sha256'] + '.pt'
        return self.root + 'data/' + _step(step) + '/' + name

    def publish(self, step, files):
        """Snapshot a complete local bundle. Identical retries reuse immutable keys."""
        if set(files) != set(_names(step)):
            raise ValueError('Incomplete or unexpected checkpoint files')
        if self._marker(step, 'retired'):
            raise ValueError('Checkpoint already retired')
        with tempfile.TemporaryDirectory() as folder:
            stage = Path(folder)
            metadata = {}
            for name in _names(step):
                path = Path(files[name])
                if path.is_symlink() or not path.is_file() or path.suffix != Path(name).suffix:
                    raise ValueError('Expected a finalized regular checkpoint file')
                before = path.stat()
                with path.open('rb') as src, (stage / name).open('xb') as dst:
                    metadata[name] = _copy(src, dst)
                after = path.stat()
                if (not os.path.samestat(before, after) or before.st_mtime_ns != after.st_mtime_ns
                        or before.st_size != after.st_size or after.st_size != metadata[name]['size']):
                    raise ValueError('Local file changed during checkpoint staging')
            manifest = self._manifest(step, metadata)
            self._controls(manifest)
            existing = self._marker(step)
            if existing and existing != manifest:
                raise ValueError('Cannot replace a completed checkpoint')
            for name, item in metadata.items():
                key = self._data(manifest, name)
                if not existing:
                    with (stage / name).open('rb') as src:
                        self._put(key, src, item['size'])
                self._read(key, item)
            if not existing:
                self._commit(manifest, 'complete')
            return manifest

    def _verified(self, step, stage=None):
        record = self._marker(step)
        if not record or self._marker(step, 'retired'):
            raise ValueError('No active checkpoint for step ' + str(step))
        self._controls(record)
        # Never join a local path or build a delete request from an object
        # name supplied by storage, including on Windows with NTFS streams.
        for name in _names(step):
            key, item = self._data(record, name), record['files'][name]
            if stage is None:
                self._read(key, item)
            else:
                with (stage / name).open('xb') as target:
                    self._read(key, item, target)
        return record

    def latest(self):
        """Return the newest verified bundle, or None when none has committed."""
        steps = self._steps()
        return self._verified(steps[-1]) if steps else None

    def restore(self, destination, step=None):
        """Verify in private staging, then rename to a fresh sibling directory."""
        if step is None:
            steps = self._steps()
            if not steps:
                raise ValueError('No completed checkpoint')
            step = steps[-1]
        destination = Path(destination)
        if destination.name in ('', '..') or os.path.lexists(destination):
            raise FileExistsError(destination)
        parent = destination.parent.resolve(strict=True)
        with tempfile.TemporaryDirectory(dir=parent) as tmp:
            record = self._verified(step, Path(tmp))
            os.rename(tmp, parent / destination.name)
        return record

    def prune(self, keep=3):
        """Keep the initial model and at least three newest complete updates."""
        if type(keep) is not int or keep < 3:
            raise ValueError('Keep at least three updates')
        steps = self._steps()
        old = steps[1:-keep]
        if not old:
            return []
        # No deletion until all survivors and all new retirement candidates
        # have passed a fresh download. A small durable receipt makes an
        # interruption between individual deletes safe to resume.
        retiring = []
        for step in steps:
            receipt = self._marker(step, 'retired') if step in old else None
            if receipt:
                if receipt != self._marker(step):
                    raise ValueError('Retirement receipt does not match checkpoint')
                retiring.append(receipt)
            else:
                record = self._verified(step)
                if step in old:
                    retiring.append(record)
        for record in retiring:
            step = record['step']
            self._commit(record, 'retired')
            for name in _names(step):
                self.client.delete_object(Bucket=self.bucket, Key=self._data(record, name))
            self.client.delete_object(Bucket=self.bucket, Key=self.root + 'complete/' + _step(step) + '.json')
        return old
