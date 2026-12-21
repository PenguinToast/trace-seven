from hashlib import sha256
import io
import json
import os
from pathlib import Path
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_archive import CheckpointArchive
from queue_archive import QueueArchive
from test_checkpoint_archive import Store


class ObjectStore(Store):
    def head_object(self, *, Bucket, Key):
        self.call('head', Bucket, Key)
        value = self.objects[Key]
        return dict(ETag=sha256(value).hexdigest()[:24], ContentLength=len(value))

    def get_object(self, *, Bucket, Key):
        response = super().get_object(Bucket=Bucket, Key=Key)
        return dict(response, ETag=sha256(self.objects[Key]).hexdigest()[:24])


class RangeStore(ObjectStore):
    fault = None

    def get_object(self, *, Bucket, Key, Range=None, IfMatch=None):
        if Range is None:
            return super().get_object(Bucket=Bucket, Key=Key)
        data = self.objects[Key]
        tag = sha256(data).hexdigest()[:24]
        if IfMatch != tag:
            raise AssertionError('Missing generation fence')
        self.call('range', Bucket, Key)
        start, end = map(int, Range.removeprefix('bytes=').split('-'))
        chunk = data[start:end+1]
        response = dict(ETag=tag, ContentLength=len(chunk), ContentRange=f'bytes {start}-{end}/{len(data)}')
        if start == 16:
            if self.fault == 'short':
                chunk = chunk[:-1]
            if self.fault == 'extra':
                chunk += b'x'
            if self.fault == 'corrupt':
                chunk = bytes([chunk[0]^1]) + chunk[1:]
            if self.fault in response:
                response[self.fault] = 'changed'
        return dict(response, Body=io.BytesIO(chunk))


class QueueTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name) / 'job.tar.gz'
        self.out = self.path.with_name('restored.tar.gz')
        self.client = ObjectStore()
        self.store = CheckpointArchive(self.client, 'archive', 'research', 'cloud-q', 'scratch')
        self.archive = QueueArchive(self.store, 'eval-a', 'a' * 64)
        self.write(b'initial')

    def write(self, data):
        with tarfile.open(self.path, 'w:gz') as tar:
            item = tarfile.TarInfo('results.json')
            item.size = len(data)
            tar.addfile(item, io.BytesIO(data))
        return sha256(self.path.read_bytes()).hexdigest()

    def uploaded(self, step, complete=False):
        digest = self.write(f'remote step {step}'.encode())
        data = self.path.read_bytes()
        key = self.archive._payload(dict(step=step, sha256=digest))
        self.client.objects[key] = data
        return step, self.out, complete, len(data), digest

    def validate(self, path):
        self.assertNotEqual(path, self.out)
        with tarfile.open(path, 'r|gz') as tar:
            self.assertEqual([m.name for m in tar], ['results.json'])

    @patch.dict(os.environ, TRACE7_R2_PARALLEL_READ='1')
    @patch('queue_archive._PARALLEL_MIN', 64)
    @patch('queue_archive._PART', 16)
    def test_ordered_ranges_preserve_prior_until_complete_verification(self):
        self.client = self.archive.client = RangeStore()
        self.out.write_bytes(b'prior')
        args = self.uploaded(1, True)
        for fault in ('short', 'extra', 'corrupt', 'ETag', 'ContentLength', 'ContentRange'):
            with self.subTest(fault=fault):
                self.client.fault = fault
                with self.assertRaises(ValueError):
                    self.archive.accept_external(*args, self.fail)
                self.assertEqual(self.out.read_bytes(), b'prior')
                self.assertNotIn(self.archive._key(1), self.client.objects)
        self.client.fault = None
        self.client.calls.clear()
        self.archive.accept_external(*args, self.validate)
        self.assertEqual(sum(op == 'range' for op, _ in self.client.calls), (args[3]+15)//16)
        self.assertEqual(self.out.read_bytes(), self.path.read_bytes())

    def test_interrupted_sdk_read_discards_stage_and_allows_same_step(self):
        from types import SimpleNamespace

        class BrokenBody(io.BytesIO):
            def read(self, size):
                if self.tell():
                    raise interrupted
                return super().read(5)

        class IncompleteReadError(Exception):
            pass

        interrupted = IncompleteReadError()
        sdk = SimpleNamespace(IncompleteReadError=IncompleteReadError)
        args = self.uploaded(1)
        stream = BrokenBody(self.path.read_bytes())
        self.out.write_bytes(b'previous')
        with (patch.dict(sys.modules, {'botocore.exceptions': sdk}),
              patch.object(self.client, 'get_object', return_value={'Body': stream}),
              self.assertRaisesRegex(ConnectionError, 'R2 readback') as caught):
            self.archive.accept_external(*args, self.fail)
        self.assertIs(caught.exception.__cause__, interrupted)
        self.assertTrue(stream.closed)
        self.assertEqual(self.out.read_bytes(), b'previous')
        self.assertNotIn(self.archive._key(1), self.client.objects)
        self.archive.accept_external(*args, self.validate)
        self.assertEqual(self.out.read_bytes(), self.path.read_bytes())

    def test_accept_external_reads_payload_once_and_replaces_after_marker(self):
        for step in range(1, 5):
            args = self.uploaded(step, step == 4)
            prior = self.out.read_bytes() if self.out.exists() else None
            self.client.calls.clear()

            def inspect(path):
                self.assertEqual(prior, self.out.read_bytes() if self.out.exists() else None)
                self.assertNotIn(self.archive._key(step), self.client.objects)
                self.validate(path)

            summary = self.archive.accept_external(*args, inspect)
            self.assertEqual(summary, dict(step=step, complete=step == 4, sha256=args[4]))
            self.assertEqual(self.out.read_bytes(), self.path.read_bytes())
            puts = [key for op, key in self.client.calls if op == 'put']
            self.assertEqual(puts, [self.archive._key(step)])
            gets = [key for op, key in self.client.calls if op == 'get' and key.endswith('.tar.gz')]
            self.assertEqual(gets, [self.archive._payload(summary)])
        self.assertEqual(len(self.client.objects), 6)
        self.assertNotIn(self.archive._key(1), self.client.objects)
        self.assertEqual(self.archive.restore(self.out.with_name('restored-copy.tar.gz')), summary)

    def test_external_bad_data_or_validator_never_publishes_or_replaces_previous(self):
        self.out.write_bytes(b'previous')
        args = self.uploaded(1)
        self.client.corrupt = self.archive._payload(dict(step=1, sha256=args[4]))
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            self.archive.accept_external(*args, self.fail)
        self.client.corrupt = None
        with self.assertRaises(ValueError):
            self.archive.accept_external(*args[:3], args[3] - 1, args[4], self.fail)

        def reject(path):
            raise ValueError('undeclared results')

        with self.assertRaisesRegex(ValueError, 'undeclared'):
            self.archive.accept_external(*args, reject)
        with self.assertRaisesRegex(ValueError, 'changed'):
            self.archive.accept_external(*args, lambda path: path.write_bytes(b'changed'))
        self.assertFalse(any(op == 'put' for op, _ in self.client.calls))
        self.assertEqual(self.out.read_bytes(), b'previous')
        self.assertCountEqual(self.out.parent.iterdir(), [self.path, self.out])

    def test_open_windows_reader_can_finish_without_interruption_or_republication(self):
        self.out.write_bytes(b'previous')
        args = self.uploaded(2, False)
        rename = os.replace
        busy = PermissionError('open for reading')
        busy.winerror = 5

        def replace(src, dst):
            if not waits:
                raise busy
            self.assertEqual(self.out.read_bytes(), b'previous')
            rename(src, dst)

        waits = []
        with patch('queue_archive.os.replace', replace), patch('queue_archive.time.sleep', waits.append):
            self.archive.accept_external(*args, self.validate)
        self.assertEqual(waits, [.05])
        self.assertEqual(self.out.read_bytes(), self.path.read_bytes())
        self.assertEqual([k for op, k in self.client.calls if op == 'put' and k == self.archive._key(2)],
                         [self.archive._key(2)])

    def test_replacement_rechecks_file_during_windows_reader_wait(self):
        args = self.uploaded(2, True)
        self.out.write_bytes(b'previous')
        busy = PermissionError('sharing violation')
        busy.winerror = 32
        with (patch('queue_archive.os.replace', side_effect=busy),
              patch('queue_archive.time.sleep', lambda _: self.out.write_bytes(b'another writer')),
              self.assertRaisesRegex(ValueError, 'changed')):
            self.archive.accept_external(*args, self.validate)
        self.assertEqual(self.out.read_bytes(), b'another writer')

    def test_external_interrupted_publication_reconciles_marker_before_local_replace(self):
        args = self.uploaded(2, True)
        self.out.write_bytes(b'prior partial')
        self.client.interrupt = ('get', self.archive._key(2))
        with self.assertRaises(TimeoutError):
            self.archive.accept_external(*args, self.validate)
        self.assertIn(self.archive._key(2), self.client.objects)
        self.assertEqual(self.out.read_bytes(), b'prior partial')
        self.client.calls.clear()
        with patch('queue_archive.os.replace', side_effect=OSError('disk busy')):
            with self.assertRaises(OSError):
                self.archive.accept_external(*args, self.validate)
        self.assertEqual(self.out.read_bytes(), b'prior partial')
        restarted = QueueArchive(self.store, 'eval-a', 'a' * 64)
        self.assertEqual(restarted.accept_external(*args, self.validate)['sha256'], args[4])
        self.assertFalse(any(op == 'put' for op, _ in self.client.calls))
        self.assertEqual(self.out.read_bytes(), self.path.read_bytes())
        for i, change in [(0, 1), (0, 3), (2, False), (3, args[3] + 1), (4, 'f' * 64)]:
            bad = list(args)
            bad[i] = change
            with self.assertRaises(ValueError):
                restarted.accept_external(*bad, self.fail)

    def test_malformed_external_identity_rejected_before_storage_access(self):
        args = self.uploaded(1)
        for i, change in [(0, 0), (1, self.out.with_suffix('.log')), (2, 1), (3, True),
                          (3, 4 * 1024**3 + 1), (4, '../foreign')]:
            bad = list(args)
            bad[i] = change
            with self.assertRaises(ValueError):
                self.archive.accept_external(*bad, self.fail)
        self.assertEqual(self.client.calls, [])

    def test_interrupted_upload_replays_different_bytes_and_downloads_only_committed_content(self):
        marker = self.archive.root + 'complete/000000000001.json'
        self.client.interrupt = ('put', marker)
        with self.assertRaises(TimeoutError):
            self.archive.publish(1, self.path, False)
        self.assertIsNone(self.archive.restore(self.out))
        self.assertFalse(self.out.exists())
        digest = self.write(b'replayed')
        expected = dict(step=1, complete=False, sha256=digest)
        self.assertEqual(self.archive.publish(1, self.path, False), expected)
        self.assertEqual(self.archive.restore(self.out), expected)
        self.assertEqual(self.out.read_bytes(), self.path.read_bytes())
        self.assertFalse((self.path.parent / 'results.json').exists())
        with self.assertRaises(ValueError):
            self.archive.restore(self.out)
        before = self.client.objects.copy()
        self.assertEqual(self.archive.publish(1, self.path, False), expected)
        with self.assertRaises(ValueError):
            self.archive.publish(1, self.path, True)
        self.write(b'conflicting')
        with self.assertRaises(ValueError):
            self.archive.publish(1, self.path, False)
        self.assertEqual(self.client.objects, before)

    def test_verified_retention_with_pagination_repeated_payloads_and_distinct_plans(self):
        for other in [QueueArchive(self.store, 'eval-b', 'a' * 64), QueueArchive(self.store, 'eval-a', 'b' * 64)]:
            other.publish(1, self.path, False)
        self.client.objects[self.store.root + 'complete/000000000000.json'] = b'other archive'
        unrelated = self.client.objects.copy()
        for i in [1, 2, 3, 5]:
            self.archive.publish(i, self.path, False)
        self.client.calls.clear()
        final = self.archive.publish(14, self.path, True)
        for op in ('get', 'head'):
            keys = [k for method, k in self.client.calls if method == op and k.endswith('.tar.gz')]
            self.assertEqual(len(keys), 1 if op == 'get' else 2)
        self.assertEqual({k: self.client.objects[k] for k in unrelated}, unrelated)
        markers = [int(k[-17:-5]) for k in self.client.objects if k.startswith(self.archive.root + 'complete/')]
        self.assertEqual(sorted(markers), [3, 5, 14])
        self.assertEqual(len([k for k in self.client.objects if k.startswith(self.archive.root + 'data/')]), 3)
        self.assertEqual(self.archive.restore(self.out), final)
        self.assertTrue(final['complete'])
        for i in (1, 9, 15):
            with self.assertRaises(ValueError):
                self.archive.publish(i, self.path, False)

    def test_corruption_aborts_publication_cleanup_or_atomic_restore(self):
        digest = sha256(self.path.read_bytes()).hexdigest()
        key = self.archive.root + f'data/000000000001/{digest}.tar.gz'
        self.client.corrupt = key
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            self.archive.publish(1, self.path, False)
        self.assertIsNone(self.archive.restore(self.out))
        self.client.corrupt = None
        for i in range(1, 4):
            self.archive.publish(i, self.path, False)
        second = key.replace('000000000001/', '000000000002/')
        self.client.objects[second] = b'x' * self.path.stat().st_size
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            self.archive.publish(4, self.path, False)
        self.assertFalse(any(op == 'delete' for op, _ in self.client.calls))
        self.client.corrupt = key.replace('000000000001/', '000000000004/')
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            self.archive.restore(self.out)
        self.assertEqual(list(self.out.parent.iterdir()), [self.path])

    def test_interrupted_prune_retries_the_existing_commit(self):
        for i in range(1, 4):
            self.archive.publish(i, self.path, False)
        marker = self.archive.root + 'complete/000000000001.json'
        self.client.interrupt = ('delete', marker)
        with self.assertRaises(TimeoutError):
            self.archive.publish(4, self.path, True)
        restarted = QueueArchive(self.store, 'eval-a', 'a' * 64)
        self.assertEqual(restarted.restore(self.out)['step'], 4)
        restarted.publish(4, self.path, True)
        self.assertNotIn(marker, self.client.objects)
        self.assertEqual(len(self.client.objects), 6)

    def test_unsafe_keys_steps_and_foreign_markers_are_not_used(self):
        for name in ('../other', 'x/y', 'other:stream', '.hidden', 'x\\y'):
            with self.assertRaises(ValueError):
                QueueArchive(self.store, name, 'a' * 64)
        with self.assertRaises(ValueError):
            QueueArchive(self.store, 'job', 'a' * 63)
        for step in (False, True, -1, 0, 1.5, 10**12):
            with self.assertRaises(ValueError):
                self.archive.publish(step, self.path, False)
        self.archive.publish(1, self.path, False)
        marker = self.archive.root + 'complete/000000000001.json'
        original = json.loads(self.client.objects[marker])
        for update in (dict(job='other'), dict(step=2), dict(sha256='../foreign'), dict(plan_sha256='b' * 64)):
            self.client.objects[marker] = json.dumps(dict(original, **update), sort_keys=True, separators=(',', ':')).encode()
            with self.assertRaises(ValueError):
                self.archive.restore(self.out)
        self.assertFalse(self.out.exists())
        self.assertFalse(any(op == 'delete' for op, _ in self.client.calls))
