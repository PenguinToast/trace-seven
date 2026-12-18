from hashlib import sha256
import io
import json
from pathlib import Path
import sys
import tarfile
import tempfile
import unittest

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
