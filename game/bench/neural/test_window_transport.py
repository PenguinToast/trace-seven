"""Execute both deployment pack commands and the operator recovery path offline."""
from dataclasses import replace
import json
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import unittest
from unittest.mock import patch

import async_cloud as cloud
from checkpoint_archive import CheckpointArchive
import cloud_queue as queue
import dual_queue
from queue_archive import QueueArchive
from test_async_cloud import Storage
import test_window_archive as fixture


class TransportTests(unittest.TestCase):
    def setUp(self):
        worker = fixture.WindowTests()
        self.addCleanup(worker.doCleanups)
        worker.setUp()
        self.worker = worker
        for i in range(5):
            worker.commit(i)
        here = Path(__file__).resolve().parent
        for name in ('queue_pack.py', 'checkpoint_window.py', 'window_archive.py'):
            shutil.copyfile(here/name, name)
        self.folder = Path('cloud-study')/('attempt-'+'b'*32)
        self.folder.mkdir(parents=True)
        spec = worker.job
        for root in (Path(), self.folder.parent):
            (root/'jobs.json').write_text(json.dumps(dict(jobs=[spec])))
        self.client = Storage()
        self.store = CheckpointArchive(self.client, 'archive', 'research', 'cloud-study', 'scratch')
        self.archive = QueueArchive(self.store, spec['name'], 'a'*64)
        self.job = cloud.Job('a'*64, 0, 0, spec, self.folder, self.archive)

    def remote(self, args):
        self.assertEqual(args[:2], ['python', '-IBc'])
        result = subprocess.run([sys.executable, *args[1:]], text=True, capture_output=True)
        if result.returncode:
            raise RuntimeError(result.stderr)
        return result.stdout

    def freeze(self, step, count, terminal):
        def execute(ssh, cmd):
            args = shlex.split(cmd)
            self.assertEqual(args[:3], ['cd', self.job.directory, '&&'])
            return self.remote(args[3:])
        with patch.object(cloud, 'execute', execute):
            item = cloud.freeze(None, self.job, step, count, terminal)
        if item:
            path = self.archive._payload(dict(step=step, sha256=item.digest))
            self.client.objects[path] = Path(item.name).read_bytes()
        return item

    @unittest.skipUnless(sys.platform.startswith('linux'), 'Linux worker uses fcntl')
    def test_frozen_receipt_and_resume_then_terminal_publication(self):
        item = self.freeze(1, 0, False)
        self.assertEqual(item.metadata['count'], 5)
        self.assertEqual(item, self.freeze(1, 0, False))
        self.assertIsNone(self.freeze(2, 5, False))
        for bad in (replace(item, metadata=dict(item.metadata, count=4)), replace(item, terminal=True)):
            with self.assertRaises(ValueError):
                cloud._accept(self.job, bad)
            self.assertEqual(self.archive._records(), [])
        record = cloud._accept(self.job, item)
        directory = Path('restore')
        directory.mkdir()
        job = self.job.spec
        groups = [[(0, job)], []]
        pending, files = dual_queue.restore(groups, self.job.key, self.store, directory)
        self.assertEqual(pending[0][0][-1], record)
        saved = files[self.job.name]
        n, pin = queue.window_manifest(saved, job, False)
        self.assertEqual(n, 5)
        with patch.object(queue, 'start', side_effect=InterruptedError) as start:
            args = (None, None, 'cd wd && ', 'wd', directory, 0, job, self.archive)
            with self.assertRaises(InterruptedError):
                queue.snapshot_job(*args, record)
            self.assertEqual(start.call_args.args[1], f'cd wd && export TRACE7_WINDOW_SHA256={pin} && ')
            saved.write_bytes(b'corrupt')
            with self.assertRaisesRegex(ValueError, 'authenticated'):
                queue.snapshot_job(*args, record)
            self.assertEqual(start.call_count, 1)
        for i in range(5, 80):
            self.worker.commit(i)
        self.worker.panels(rounds=40, mid=16)
        Path('reports/window-a.exit').write_text('0')
        final = self.freeze(2, 5, True)
        self.assertEqual(final.metadata['count'], 80)
        with self.assertRaises(ValueError):
            cloud._accept(self.job, replace(final, terminal=False))
        self.assertEqual(self.archive._records()[-1]['sha256'], item.digest)
        cloud._accept(self.job, final)
        terminal = Path('finished')
        terminal.mkdir()
        pending, _ = dual_queue.restore(groups, self.job.key, self.store, terminal)
        self.assertEqual(pending, [[], []])

    def test_direct_recovery_rejects_legacy_job_and_changed_deployment(self):
        job = self.job.spec
        command = shlex.split(queue.window_pack_command(job, 0, 'partial', 0))
        stamp = json.loads(self.remote(command))
        self.assertEqual(stamp['count'], 5)
        path = self.worker.target
        queue.check_snapshot(path, job, False, 5)
        with self.assertRaisesRegex(ValueError, 'without window job'):
            queue.contents(path, dict(job, args=['bench/neural/native_trial.py']))
        with self.assertRaises(ValueError):
            queue.contents(path, dict(job, args=job['args'][:-1]+['other']))
        Path('window_archive.py').write_bytes(b'raise AssertionError()')
        with self.assertRaisesRegex(RuntimeError, 'Window packer changed'):
            self.remote(command)
