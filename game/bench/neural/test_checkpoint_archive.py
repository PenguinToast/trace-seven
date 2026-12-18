from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import tempfile
import unittest

from checkpoint_archive import CheckpointArchive


class ServiceError(Exception):
    def __init__(self, code):
        self.response = {'Error': {'Code': code}}


class Store:
    """Small private object store with conditional writes and two-key pages."""

    def __init__(self):
        self.objects = {}
        self.calls = []
        self.interrupt = None
        self.corrupt = None

    def call(self, method, bucket, key):
        if bucket != 'archive':
            raise AssertionError('Wrong bucket')
        self.calls.append((method, key))
        if self.interrupt == (method, key):
            self.interrupt = None
            raise TimeoutError()

    def get_object(self, *, Bucket, Key):
        self.call('get', Bucket, Key)
        if Key not in self.objects:
            raise ServiceError('NoSuchKey')
        value = self.objects[Key]
        if self.corrupt == Key:
            value = bytes([value[0] ^ 1]) + value[1:]
        return {'Body': BytesIO(value), 'ContentLength': len(value)}

    def put_object(self, *, Bucket, Key, Body, ContentLength, IfNoneMatch):
        self.call('put', Bucket, Key)
        value = Body if isinstance(Body, bytes) else Body.read()
        if IfNoneMatch != '*' or len(value) != ContentLength:
            raise AssertionError('Missing conditional write or length')
        if Key in self.objects:
            raise ServiceError('PreconditionFailed')
        self.objects[Key] = value

    def delete_object(self, *, Bucket, Key):
        self.call('delete', Bucket, Key)
        self.objects.pop(Key, None)

    def list_objects_v2(self, *, Bucket, Prefix, ContinuationToken='0'):
        self.call('list', Bucket, Prefix)
        start = int(ContinuationToken)
        keys = sorted(key for key in self.objects if key.startswith(Prefix))
        return dict(Contents=[dict(Key=key) for key in keys[start:start+2]],
                    IsTruncated=len(keys) > start+2, NextContinuationToken=str(start+2))


class ArchiveTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.store = Store()
        self.archive = self.client()

    def client(self, run='trial', lane='scratch', prefix='dev/bundles'):
        return CheckpointArchive(self.store, 'archive', prefix, run, lane)

    def files(self, step):
        name = 'initial.pt' if not step else f'{step - 1:04d}.pt'
        files = {key: self.root / key for key in (name, 'plan.json', 'workload.json')}
        for key, path in files.items():
            path.write_bytes(f'weight-{step}'.encode() if key == name else json.dumps({'key': key}).encode())
        return files

    def publish(self, *steps):
        for step in steps:
            self.archive.publish(step, self.files(step))

    def payload(self, step, data=None):
        if data is None:
            data = f'weight-{step}'.encode()
        leaf = sha256(data).hexdigest() + '.pt' if step else 'initial.pt'
        return self.archive.root + f'data/{step:012d}/' + leaf

    def test_interrupted_publish_is_invisible_and_retry_is_immutable(self):
        self.assertIsNone(self.archive.latest())
        self.publish(0)
        files = self.files(1)
        self.store.interrupt = ('put', self.payload(1))
        with self.assertRaises(TimeoutError):
            self.archive.publish(1, files)
        self.assertEqual(self.archive.latest()['step'], 0)
        record = self.archive.publish(1, files)
        key = self.archive.root + 'complete/000000000001.json'
        first = self.store.calls.index(('put', key))
        for name in ('plan.json', 'workload.json'):
            self.assertIn(('get', self.archive.root + 'data/000000000001/' + name), self.store.calls[:first])
        self.assertIn(('get', self.payload(1)), self.store.calls[:first])
        self.assertEqual(record['files']['0000.pt']['sha256'], sha256(b'weight-1').hexdigest())
        before = self.store.objects.copy()
        self.assertEqual(self.archive.publish(1, files), record)
        files['0000.pt'].write_bytes(b'other')
        with self.assertRaises(ValueError):
            self.archive.publish(1, files)
        self.assertEqual(self.store.objects, before)

    def test_replayed_iteration_after_payload_upload_can_commit_different_bytes(self):
        self.publish(0)
        initial = self.store.objects.copy()
        self.store.interrupt = ('put', self.archive.root + 'complete/000000000001.json')
        with self.assertRaises(TimeoutError):
            self.publish(1)
        self.assertEqual(self.store.objects[self.payload(1)], b'weight-1')
        self.assertEqual(self.archive.latest()['step'], 0)

        replay = b'other-device'
        files = self.files(1)
        files['0000.pt'].write_bytes(replay)
        restarted = self.client()
        record = restarted.publish(1, files)
        self.assertEqual(record['files']['0000.pt']['sha256'], sha256(replay).hexdigest())
        self.assertEqual(self.store.objects[self.payload(1, replay)], replay)
        destination = self.root / 'restored'
        self.assertEqual(restarted.restore(destination), record)
        self.assertEqual((destination / '0000.pt').read_bytes(), replay)

        self.publish(2, 3, 4)
        self.assertEqual(restarted.prune(), [1])
        self.assertNotIn(self.payload(1, replay), self.store.objects)
        self.assertEqual(self.store.objects[self.payload(1)], b'weight-1')
        self.assertEqual({k: self.store.objects[k] for k in initial}, initial)

    def test_missing_initial_partial_files_and_changed_plan_never_publish(self):
        with self.assertRaises(ValueError):
            self.publish(1)
        self.assertFalse(self.store.objects)
        self.publish(0)
        for mode in ('missing', 'partial', 'empty', 'plan', 'workload'):
            files = self.files(1)
            if mode == 'missing':
                del files['plan.json']
            elif mode == 'partial':
                files['0000.pt'] = files['0000.pt'].rename(self.root / '0000.partial')
            elif mode == 'empty':
                files['0000.pt'].write_bytes(b'')
            else:
                files[mode + '.json'].write_bytes(b'{}')
            with self.subTest(mode=mode), self.assertRaises(ValueError):
                self.archive.publish(1, files)
        self.assertEqual(self.archive.latest()['step'], 0)

    def test_corrupt_body_blocks_publication_or_restore_and_leaves_no_partial_directory(self):
        self.publish(0)
        self.store.corrupt = self.payload(3)
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            self.publish(3)
        self.assertEqual(self.archive.latest()['step'], 0)
        self.store.corrupt = None
        self.publish(3)
        destination = self.root / 'recovered'
        self.store.corrupt = self.archive.root + 'data/000000000003/plan.json'
        prior = set(self.root.iterdir())
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            self.archive.restore(destination)
        self.assertEqual(set(self.root.iterdir()), prior)
        self.store.corrupt = None
        self.assertEqual(self.archive.restore(destination), self.archive.latest())
        self.assertEqual({f.name: f.read_bytes() for f in destination.iterdir()},
                         {name: path.read_bytes() for name, path in self.files(3).items()})
        with self.assertRaises(FileExistsError):
            self.archive.restore(destination, 0)
        self.assertEqual(self.archive.restore(self.root / 'origin', 0)['step'], 0)

    def test_hostile_storage_paths_and_cross_lane_records_are_never_followed(self):
        self.publish(0)
        marker = self.archive.root + 'complete/000000000000.json'
        record = json.loads(self.store.objects[marker])
        for name in ('../outside.pt', '..\\outside.pt', 'C:\\Windows\\x', 'CON', 'initial.pt:stream', 'x. '):
            files = dict(record['files'])
            files[name] = files.pop('initial.pt')
            self.store.objects[marker] = json.dumps(dict(record, files=files), sort_keys=True, separators=(',', ':')).encode()
            with self.subTest(name=name), self.assertRaises(ValueError):
                self.archive.restore(self.root / 'hostile')
        self.assertFalse((self.root / 'outside.pt').exists())
        other = self.client(lane='imitation')
        self.store.objects[other.root + 'complete/000000000000.json'] = self.archive._encode(record)
        with self.assertRaises(ValueError):
            other.latest()
        for option in [dict(prefix=''), dict(prefix='/bad'), dict(prefix='a/../b'), dict(run='x/y'),
                       dict(run='..'), dict(lane='other')]:
            with self.subTest(option=option), self.assertRaises(ValueError):
                self.client(**option)

    def test_verify_every_survivor_before_deleting_and_isolate_retention_by_run_and_lane(self):
        for other in [self.client(run='trial-2'), self.client(lane='imitation')]:
            for step in range(5):
                other.publish(step, self.files(step))
        unrelated = self.store.objects.copy()
        self.publish(0, 1, 2, 3, 4, 10)
        with self.assertRaises(ValueError):
            self.archive.prune(2)
        for step in (0, 2, 10):
            self.store.corrupt = self.payload(step)
            with self.assertRaisesRegex(ValueError, 'SHA-256'):
                self.archive.prune()
            self.assertFalse(any(action == 'delete' for action, _ in self.store.calls))
        self.store.corrupt = None
        self.assertEqual(self.archive.prune(4), [1])
        self.assertEqual(self.archive.prune(), [2])
        self.assertEqual(self.archive.prune(), [])
        self.assertEqual(self.archive.latest()['step'], 10)
        for step in (0, 3, 4, 10):
            self.archive.restore(self.root / str(step), step)
        self.assertEqual({k: self.store.objects[k] for k in unrelated}, unrelated)
        deleted = {k for op, k in self.store.calls if op == 'delete'}
        self.assertEqual(deleted, {key for i in (1, 2) for key in (
            self.archive.root + f'complete/{i:012d}.json', self.payload(i),
            self.archive.root + f'data/{i:012d}/workload.json', self.archive.root + f'data/{i:012d}/plan.json')})

    def test_restart_mid_cleanup_and_avoid_deletes_after_bad_listing(self):
        self.publish(0, 1, 2, 3, 4)
        rogue = self.archive.root + 'complete/../../../imitation'
        self.store.objects[rogue] = b'{}'
        with self.assertRaises(ValueError):
            self.archive.prune()
        self.assertFalse(any(action == 'delete' for action, _ in self.store.calls))
        del self.store.objects[rogue]
        self.store.interrupt = ('delete', self.archive.root + 'data/000000000001/plan.json')
        with self.assertRaises(TimeoutError):
            self.archive.prune()
        with self.assertRaises(ValueError):
            self.publish(1)
        self.assertEqual(self.archive.latest()['step'], 4)
        self.assertEqual(self.client().prune(), [1])
        self.assertEqual(self.archive.prune(), [])
        self.assertFalse(any('data/000000000001/' in k for k in self.store.objects))
