"""Exercise the real packer, journal and archive against local files and fakes."""
from contextlib import chdir, redirect_stdout
from dataclasses import replace
from hashlib import sha256
from io import StringIO
import json
import os
from pathlib import Path
import shlex
import sys
import tempfile
from threading import Event
from types import SimpleNamespace
import unittest
from unittest.mock import MagicMock, Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud as cloud
from async_snapshot import UploadFailed, UploadQueue
from checkpoint_archive import CheckpointArchive
import queue_pack
from queue_archive import QueueArchive
from test_checkpoint_archive import ServiceError
from test_queue_archive import ObjectStore


class Storage(ObjectStore):
    def head_object(self, *, Bucket, Key):
        if Key not in self.objects:
            raise ServiceError('404')
        return super().head_object(Bucket=Bucket, Key=Key)


class CloudTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        base = Path(tmp.name).resolve()
        self.worker = base / 'worker'
        self.folder = base / 'cloud-study' / ('attempt-' + 'c' * 32)
        self.folder.mkdir(parents=True)
        self.client = Storage()
        store = CheckpointArchive(self.client, 'archive', 'research', 'cloud-study', 'scratch')
        archive = QueueArchive(store, 'rate-b', 'a' * 64)
        spec = dict(name='rate-b', args=['bench/neural/native_trial.py'], outputs=['.neural/run'])
        self.job = cloud.Job('a' * 64, 1, 0, spec, self.folder, archive)
        self.output = self.folder / 'rate-b.tar.gz'
        self.arm = self.worker / '.neural/run/scratch'
        self.arm.mkdir(parents=True)
        (self.arm / '0000.ready.json').write_text('{}')
        (self.arm / '0000.pt').write_bytes(b'committed')
        (self.arm / '0001.pt').write_bytes(b'in flight')
        (self.worker / 'reports').mkdir()
        (self.worker / 'reports/rate-b.log').write_text('started')
        (self.worker / 'reports/rate-b.exit').write_text('0')
        (self.worker / 'queue_pack.py').write_bytes(Path(queue_pack.__file__).read_bytes())
        for directory in (self.worker, self.folder.parent):
            (directory / 'jobs.json').write_text(json.dumps({'jobs': [spec]}))
        self.budget, self.guard, self.note = Mock(), Mock(), Mock()
        self.connection = MagicMock()
        self.ssh = self.connection.return_value.__enter__.return_value
        self.dispatch = cloud.Dispatcher({(self.job.key, self.job.name): self.job},
                                         self.connection, self.budget, self.guard, self.note)
        self.status = 'put-' + '1' * 32 + '.status'

    def freeze(self, step=1, count=0, terminal=False, rename=os.replace, *, free=32 << 30, resource=None):
        # Run the exact inline Linux script in a fresh local directory. Stub the
        # OS lock/fsync, free-space query and subprocess boundary on Windows.
        def pack(args):
            spec = json.loads(Path('jobs.json').read_bytes())['jobs'][int(args[-3])]
            return json.dumps(queue_pack.snapshot(spec, args[-2] == 'complete', int(args[-1])))

        def execute(ssh, command):
            fields = shlex.split(command)
            self.assertEqual(fields[:6], ['cd', self.job.directory, '&&', 'python', '-IBc', cloud._PACK])
            output = StringIO()
            modules = dict(fcntl=Mock(), os=SimpleNamespace(**{
                               **vars(os), 'open': Mock(), 'fsync': Mock(), 'close': Mock(), 'replace': rename}),
                           shutil=Mock(disk_usage=lambda _: SimpleNamespace(free=free)), resource=resource,
                           subprocess=Mock(check_output=pack))
            with chdir(self.worker), patch.dict(sys.modules, modules), redirect_stdout(output), \
                    patch.object(sys, 'argv', ['-c', *fields[6:]]):
                try:
                    exec(cloud._PACK, {})
                except SystemExit as exc:
                    self.assertEqual(exc.code, 0)
            return output.getvalue()
        with patch.object(cloud, 'execute', execute):
            return cloud.freeze(self.ssh, self.job, step, count, terminal)

    def test_sparse_freeze_reserves_two_packs_and_enforces_its_limit(self):
        # One GiB of headroom, plus simultaneous half-GiB packs on both GPUs.
        resource = Mock(RLIMIT_FSIZE=1, RLIM_INFINITY=-1)
        resource.getrlimit.return_value = (-1, -1)
        with self.assertRaisesRegex(OSError, 'Insufficient staging room'):
            self.freeze(free=(5 << 30)-1)
        with patch.object(cloud, 'freeze_bound', return_value=512 << 20):
            with self.assertRaisesRegex(OSError, 'Insufficient staging room'):
                self.freeze(free=(2 << 30)-1, resource=resource)
            self.freeze(free=2 << 30, resource=resource)
        resource.setrlimit.assert_called_once_with(1, (512 << 20, -1))

    def test_small_bound_only_for_pinned_sparse_streams(self):
        import frontier_plan
        import stream_plan
        for plan in (stream_plan, frontier_plan):
            for name in plan.SEEDS:
                job = replace(self.job, key=plan.LAUNCH, spec=dict(name=name, args=['--window-curve']))
                self.assertEqual(cloud.freeze_bound(job), 512 << 20)
                for other in (replace(job, key='0'*64), replace(job, spec=dict(name=name)),
                              replace(job, spec=dict(name='different', args=['--window-curve']))):
                    self.assertEqual(cloud.freeze_bound(other), 4 << 30)

    def test_new_arm_and_panel_do_not_shift_older_checkpoints_or_include_unready_weights(self):
        import tarfile
        import random
        # Make the second arm sort before the first. It is created later.
        old = self.arm / '0000.pt'
        old.write_bytes(random.Random(43).randbytes(262144))
        os.utime(old, (1600000000, 1600000000))
        first = self.worker / self.freeze().name
        with tarfile.open(first) as tar:
            self.assertEqual(tar.getnames()[0], '.neural/run/scratch/0000.pt')
            self.assertNotIn('.neural/run/scratch/0001.pt', tar.getnames())
        other = self.arm.parent / 'boost'
        other.mkdir()
        (other / '0000.ready.json').write_text('{}')
        (other / '0000.pt').write_bytes(b'second')
        (self.worker / 'reports/rate-b.log').write_text('finished')
        (self.arm / '0001.ready.json').write_text('{}')
        final = self.worker / self.freeze(2, 1, True).name
        self.assertEqual(first.read_bytes()[:131072], final.read_bytes()[:131072])
        self.assertEqual(cloud.cloud_queue.contents(final, self.job.spec), 3)
        with tarfile.open(final) as tar:
            self.assertEqual(tar.extractfile('reports/rate-b.log').read(), b'finished')
            self.assertEqual(tar.extractfile('.neural/run/boost/0000.pt').read(), b'second')

    def test_freeze_recovers_between_renames_without_repacking_newer_round(self):
        def interrupt(src, dest):
            if str(dest).endswith('.json'):
                raise OSError('lost worker')
            os.replace(src, dest)

        with self.assertRaisesRegex(OSError, 'lost worker'):
            self.freeze(rename=interrupt)
        path = self.worker / cloud.filename(self.job.name, 1)
        original = path.read_bytes()
        self.assertEqual(cloud.cloud_queue.contents(path, self.job.spec), 1)
        (self.arm / '0001.ready.json').write_text('{}')
        item = self.freeze()
        self.assertEqual(item.digest, sha256(original).hexdigest())
        self.assertEqual(item.metadata['count'], 1)
        self.assertEqual(item, self.freeze())
        self.assertEqual(self.freeze(2, 1, True).metadata['count'], 2)
        self.assertEqual(path.read_bytes(), original)

    def test_damaged_or_unacknowledged_freeze_is_never_overwritten(self):
        item = self.freeze()
        path = self.worker / item.name
        path.write_bytes(b'changed')
        with self.assertRaises(ValueError):
            self.freeze()
        (self.worker / (item.name + '.json')).unlink()
        with self.assertRaises(ValueError):
            self.freeze()
        self.assertEqual(path.read_bytes(), b'changed')

    def test_freeze_requires_deployed_manifest_success_and_new_partial_markers(self):
        self.assertIsNone(self.freeze(count=1))
        (self.worker / 'reports/rate-b.exit').write_text('1')
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            self.freeze(terminal=True)
        (self.worker / 'jobs.json').write_text('{}')
        with self.assertRaisesRegex(ValueError, 'deployment'):
            self.freeze()

    def test_changed_destination_or_attempt_rejected_before_any_upload(self):
        item = self.freeze()
        for changed in [replace(item, name='other.tar.gz'), replace(item, slot=0),
                        replace(item, step=2), replace(item, size=cloud.MAX_BYTES + 1),
                        *(replace(item, metadata={**item.metadata, k: v}) for k, v in
                          [('count', True), ('count', -1), ('attempt', 'other'), ('md5', 'abc')])]:
            with self.assertRaises(ValueError):
                self.dispatch(changed)
        for field, value in [('plan', 'd' * 64), ('job', 'other')]:
            with self.assertRaises((KeyError, ValueError)):
                self.dispatch(replace(item, **{field: value}))
        self.job.archive.scope['run'] = 'other'
        with self.assertRaises(ValueError):
            self.dispatch(item)
        self.connection.assert_not_called()
        self.assertFalse(self.client.calls)

    def test_upload_commit_readback_and_restart_without_another_put(self):
        item = self.freeze(terminal=True)
        key = self.job.archive._payload(dict(step=1, sha256=item.digest))
        data = (self.worker / item.name).read_bytes()

        def send(*args):
            self.assertEqual(args, (self.ssh, self.budget, self.job.archive, key,
                                    self.job.directory, item.name, item.size, item.digest,
                                    item.metadata['md5']))
            self.client.objects[key] = data
            return self.status

        with patch.object(cloud.direct_r2, 'send', side_effect=send) as upload, \
                patch.object(cloud, 'execute', side_effect=OSError('cleanup disconnected')):
            with UploadQueue(self.folder, self.dispatch) as q:
                record = q.submit(item).result(5)
            self.assertEqual(record, dict(step=1, sha256=item.digest, complete=True))
            self.assertEqual(self.output.read_bytes(), data)
            self.assertEqual([k for op, k in self.client.calls if op == 'put'], [self.job.archive._key(1)])
            # Simulate lost local output and a missing queue acknowledgement.
            self.output.unlink()
            self.assertEqual(self.dispatch(item), record)
            self.assertEqual(self.output.read_bytes(), data)
            upload.assert_called_once()
            self.assertEqual(self.client.calls.count(('get', key)), 2)
            self.assertNotIn('https:', (self.folder / 'uploads.json').read_text())

    def test_existing_object_requires_full_hash_and_marker_validation(self):
        item = self.freeze()
        key = self.job.archive._payload(dict(step=1, sha256=item.digest))
        self.client.objects[key] = b'x' * item.size
        self.output.write_bytes(b'previous')
        with patch.object(cloud.direct_r2, 'send') as send:
            with self.assertRaisesRegex(ValueError, 'SHA-256'):
                self.dispatch(item)
            self.client.objects[key] = (self.worker / item.name).read_bytes()
            with self.assertRaisesRegex(ValueError, 'markers'):
                self.dispatch(replace(item, metadata={**item.metadata, 'count': 2}))
            send.assert_not_called()
        self.assertEqual(self.output.read_bytes(), b'previous')
        self.assertNotIn(self.job.archive._key(1), self.client.objects)
        self.connection.assert_not_called()

    def test_large_upload_uses_ranges_and_still_requires_full_validation(self):
        item = self.freeze(terminal=True)
        key = self.job.archive._payload(dict(step=1, sha256=item.digest))

        def upload(*args, parallel):
            self.assertEqual(parallel, 4)
            self.assertEqual(args[4:9], (key, self.job.directory + '/' + item.name,
                             self.folder / (item.name + '.multipart'), item.size, item.digest))
            self.client.objects[key] = b'x' * item.size

        with patch.object(cloud, 'MULTIPART_BYTES', 1), patch.object(cloud.direct_r2, 'send') as send, \
                patch.object(cloud.worker_parts, 'transfer', side_effect=upload) as transfer:
            with self.assertRaisesRegex(ValueError, 'SHA-256'):
                self.dispatch(item)
            transfer.assert_called_once()
            send.assert_not_called()
        self.assertFalse(self.output.exists())
        self.assertNotIn(self.job.archive._key(1), self.client.objects)

    def test_no_regrant_for_old_or_stalled_detached_upload(self):
        item = self.freeze()
        path = self.folder / (item.name + '.transfer')
        pending = dict(status=self.status, digest=item.digest, start=10)
        cloud._remember(path, pending)
        clock = Mock(time=lambda: 9000)
        clock.monotonic.side_effect = [0, 901]
        with patch.object(cloud, 'MULTIPART_BYTES', 1), patch.object(cloud.direct_r2, 'send') as send, \
                patch.object(cloud.worker_parts, 'transfer') as upload, patch.object(cloud, 'time', clock), \
                patch.object(cloud, 'execute', return_value=''), patch.object(cloud.direct_r2, 'wait',
                side_effect=lambda *args, check, **kw: check()), self.assertRaises(TimeoutError):
            self.dispatch(item)
        self.assertEqual(json.loads(path.read_bytes()), pending)
        send.assert_not_called()
        upload.assert_not_called()

    def pending(self, *items):
        """Leave an intact journal as if the controller lost its lease."""
        ready = Event()

        def expired(item):
            ready.wait(5)
            raise RuntimeError('lease expired')

        with self.assertRaises(UploadFailed):
            with UploadQueue(self.folder, expired) as q:
                for item in items:
                    q.submit(item)
                ready.set()

    def test_reconcile_without_worker_verifies_and_publishes_once(self):
        item = self.freeze(terminal=True)
        self.pending(item)
        archive = self.job.archive
        key = archive._payload(dict(step=1, sha256=item.digest))
        data = (self.worker / item.name).read_bytes()
        self.client.objects[key] = data
        expected = {item.key: dict(step=1, complete=True, sha256=item.digest)}
        with patch.object(cloud, 'direct_r2', spec=[]) as grants, patch.object(cloud, 'execute') as ssh:
            # Publication survived but the acknowledgement and local install did not.
            self.client.interrupt = ('get', archive._key(1))
            with self.assertRaises(UploadFailed):
                cloud.reconcile(self.folder, self.dispatch.jobs)
            self.assertFalse(self.output.exists())
            self.assertIn(archive._key(1), self.client.objects)
            self.assertEqual(cloud.reconcile(self.folder, self.dispatch.jobs), expected)
            self.assertEqual(self.output.read_bytes(), data)
            self.assertEqual([k for op, k in self.client.calls if op == 'put'], [archive._key(1)])
            self.assertEqual(self.client.calls.count(('get', key)), 2)
            self.client.calls.clear()
            self.assertEqual(cloud.reconcile(self.folder, self.dispatch.jobs), expected)
            self.assertEqual(self.client.calls, [])
            self.assertEqual(grants.mock_calls, [])
            ssh.assert_not_called()

    def test_reconcile_invalid_or_missing_object_keeps_last_good_archive_and_order(self):
        first = self.freeze()
        terminal = self.freeze(2, 1, True)
        self.pending(first, terminal)
        self.output.write_bytes(b'prior')
        archive = self.job.archive
        keys = [archive._payload(dict(step=i.step, sha256=i.digest)) for i in (first, terminal)]
        self.client.objects[keys[1]] = (self.worker / terminal.name).read_bytes()
        for invalid in (None, b'x' * first.size):
            if invalid:
                self.client.objects[keys[0]] = invalid
            with self.assertRaises(UploadFailed):
                cloud.reconcile(self.folder, self.dispatch.jobs)
            self.assertEqual(self.output.read_bytes(), b'prior')
            self.assertFalse(any(op == 'put' for op, _ in self.client.calls))
            self.assertNotIn(('get', keys[1]), self.client.calls)
        self.client.objects[keys[0]] = (self.worker / first.name).read_bytes()
        result = cloud.reconcile(self.folder, self.dispatch.jobs)
        self.assertFalse(result[first.key]['complete'])
        self.assertTrue(result[terminal.key]['complete'])
        self.assertEqual(self.output.read_bytes(), self.client.objects[keys[1]])

    def test_reconcile_rejects_a_different_attempt_and_preserves_independent_progress(self):
        item = self.freeze()
        wrong = replace(item, job='rate-c', slot=0, name=cloud.filename('rate-c', 1),
                        metadata={**item.metadata, 'attempt': 'other'})
        store = CheckpointArchive(self.client, 'archive', 'research', 'cloud-study', 'scratch')
        other = replace(self.job, slot=0, spec=dict(self.job.spec, name='rate-c'),
                        archive=QueueArchive(store, 'rate-c', item.plan))
        self.pending(wrong, item)
        key = self.job.archive._payload(dict(step=1, sha256=item.digest))
        self.client.objects[key] = (self.worker / item.name).read_bytes()
        jobs = {**self.dispatch.jobs, (item.plan, 'rate-c'): other}
        with self.assertRaises(UploadFailed):
            cloud.reconcile(self.folder, jobs)
        self.assertFalse(any(k.startswith(other.archive.root) for _, k in self.client.calls))
        self.assertEqual(self.output.read_bytes(), self.client.objects[key])
        bad, good = json.loads((self.folder / 'uploads.json').read_bytes())['rows']
        self.assertIsNone(bad['record'])
        self.assertEqual(good['record']['sha256'], item.digest)

    def test_follow_status_without_resigning_then_forget_definitive_failure(self):
        item = self.freeze()
        status = self.folder / (item.name + '.transfer')
        clock = Mock(time=lambda: 100)
        clock.monotonic.side_effect = [0, 0, 60]
        with patch.object(cloud.direct_r2, 'send', return_value=self.status) as send, \
                patch.object(cloud, 'time', clock), patch.object(cloud.direct_r2, 'wait') as wait:
            wait.side_effect = OSError('lost channel')
            with self.assertRaisesRegex(OSError, 'lost channel'):
                self.dispatch(item)
            self.assertEqual(json.loads(status.read_bytes()),
                             dict(status=self.status, digest=item.digest, start=100))
            wait.side_effect = lambda *args, check, **kw: check()
            with patch.object(cloud, 'execute', return_value='result=403') as execute, \
                    self.assertRaisesRegex(OSError, 'PUT failed'):
                self.dispatch(item)
            self.assertIn(self.status, execute.call_args.args[1])
            self.assertFalse(status.exists())
            send.assert_called_once()
        self.assertFalse(self.output.exists())
