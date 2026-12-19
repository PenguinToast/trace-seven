"""Exercise live E542 retirement under the actual isolated Linux command."""
from hashlib import sha256
import json
from pathlib import Path
import shlex
import shutil
import sys
import unittest
from unittest.mock import MagicMock, Mock, patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import async_cloud as cloud
from checkpoint_archive import CheckpointArchive
from queue_archive import QueueArchive
import span_retire
import span_window
import test_span_window
import test_window_transport
from test_async_cloud import Storage


@unittest.skipUnless(sys.platform.startswith('linux'), 'The two-GPU worker uses Linux directory fsync')
class LiveRetirement(unittest.TestCase):
    remote = test_window_transport.TransportTests.remote
    freeze = test_window_transport.TransportTests.freeze

    def setUp(self):
        self.worker = w = test_span_window.SpanWindow()
        self.addCleanup(w.doCleanups)
        w.setUp()
        for i in range(7):
            w.commit(i)
        for name in ('queue_pack.py', 'checkpoint_window.py', 'window_archive.py', 'span_window.py'):
            shutil.copyfile(HERE/name, name)
        folder = Path('cloud-span-e542')/('attempt-'+'b'*32)
        folder.mkdir(parents=True)
        for directory in (Path(), folder.parent):
            (directory/'jobs.json').write_text(json.dumps(dict(jobs=[w.job])))
        self.client = Storage()
        store = CheckpointArchive(self.client, 'archive', 'research', 'cloud-span-e542', 'scratch')
        self.archive = QueueArchive(store, w.job['name'], 'a'*64)
        self.job = cloud.Job('a'*64, 0, 0, w.job, folder, self.archive)

    def run_worker(self, ssh, command):
        args = shlex.split(command)
        self.assertEqual(args[:3], ['cd', self.job.directory, '&&'])
        if args[3] == 'test':
            return ''
        return self.remote(args[3:])

    def publish(self, item):
        dispatch = cloud.Dispatcher({(self.job.key, self.job.name): self.job}, MagicMock(), Mock(), Mock(), Mock())
        with patch.object(dispatch, 'transfer'), patch.object(cloud, 'execute', self.run_worker):
            return dispatch(item)

    def test_verified_prefix_can_be_pruned_even_when_other_updates_have_finished(self):
        w = self.worker
        item = self.freeze(1, 0, False)
        w.commit(7)
        self.assertEqual(self.publish(item)['sha256'], item.digest)
        doc = json.loads((w.root/'retired.span').read_bytes())
        self.assertEqual(doc['count'], 7)
        self.assertEqual(len(doc['omitted']), 5)
        self.assertEqual({p.relative_to(w.root).as_posix() for p in w.root.rglob('*.pt')},
                         {'scratch.pt', 'lane0/0003.pt', 'lane1/0002.pt', 'lane1/0003.pt'})
        self.assertEqual(self.publish(item)['sha256'], item.digest)
        nxt = self.freeze(2, 7, False)
        self.publish(nxt)
        self.assertEqual(len(list(w.root.rglob('*.pt'))), 3)
        self.assertEqual(len(list(w.root.rglob('*.ready.json'))), 8)
        with self.assertRaisesRegex(ValueError, 'Regressed'):
            span_retire.retire(w.job, 7, False, sha256(span_window.encode(doc)).hexdigest())

    def test_corrupted_readback_or_worker_bytes_cannot_authorize_deletion(self):
        w = self.worker
        item = self.freeze(1, 0, False)
        obj = self.archive._payload(dict(step=1, sha256=item.digest))
        self.client.objects[obj] = b'broken'
        with self.assertRaises((ValueError, RuntimeError)):
            self.publish(item)
        self.client.objects[obj] = Path(item.name).read_bytes()
        with self.assertRaisesRegex(ValueError, 'Unverified'):
            span_retire.retire(w.job, 7, False, '0'*64)
        (w.root/'lane0/0001.pt').write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'Changed local checkpoint'):
            self.publish(item)
        self.assertEqual(len(list(w.root.rglob('*.pt'))), 8)
        self.assertFalse((w.root/'retired.span').exists())


if __name__ == '__main__':
    unittest.main()
