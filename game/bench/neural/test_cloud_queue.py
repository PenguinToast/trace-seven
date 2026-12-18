"""Boundary tests for transferring trusted plans and untrusted worker data."""
import json
import os
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue as q
import cloud_vast as v
import queue_pack


class QueueTests(unittest.TestCase):
    def setUp(self):
        home = Path.cwd()
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.addCleanup(os.chdir, home)
        os.chdir(temp.name)
        self.root = Path('.neural/example')
        self.root.mkdir(parents=True)
        Path('reports').mkdir()
        Path('reports/example.log').write_text('start\n')
        self.job = dict(name='example', args=['.neural/example-source/bench/neural/scale.py'],
                        outputs=['.neural/example'])

    def test_omit_uncommitted_scale_updates(self):
        q.review([self.job])
        path = self.root / 'scratch-002048.pt'
        path.write_bytes(b'complete')
        (self.root / 'scratch-004096.pt').write_bytes(b'incomplete')
        self.assertEqual(queue_pack.snapshot(self.job, False, 0), {'count': 0})
        path.with_suffix('.json').write_text(json.dumps(dict(sha256=q.digest(path))))
        stamp = queue_pack.snapshot(self.job, False, 0)
        file = Path('snapshot.tar.gz')
        self.assertEqual(stamp, dict(count=1, sha256=q.digest(file)))
        self.assertEqual(q.contents(file, self.job), 1)
        with tarfile.open(file) as tar:
            self.assertNotIn('.neural/example/scratch-004096.pt', tar.getnames())
        path.write_bytes(b'corrupt')
        with self.assertRaises(ValueError):
            queue_pack.snapshot(self.job, False, 0)

    def test_only_marked_native_rounds(self):
        self.job['args'] = ['.neural/example-source/bench/neural/native_trial.py']
        run = self.root / 'control'
        run.mkdir()
        for item in ['0000.ready.json', '0000.pt', 'args.json', '0001.pt', '0001.partial']:
            (run / item).write_bytes(b'test')
        queue_pack.snapshot(self.job, False, 0)
        file = Path('snapshot.tar.gz')
        self.assertEqual(q.contents(file, self.job), 1)
        with tarfile.open(file) as tar:
            self.assertEqual(set(tar.getnames()), {'reports/example.log', '.neural/example/control/args.json',
                             '.neural/example/control/0000.ready.json', '.neural/example/control/0000.pt'})

    def test_tar_is_data_only(self):
        file = Path('bad.tar.gz')
        for path in ('../model.pt', '.neural/example/../x.json', '.neural/example/worker.py',
                     '.neural/example2/trick.json', 'C:/file.pt', '.neural/example/model.pt:stream',
                     '.neural/example/link.json'):
            with tarfile.open(file, 'w:gz') as tar:
                tar.add('reports/example.log')
                entry = tarfile.TarInfo(path)
                if path.endswith('link.json'):
                    entry.type, entry.linkname = tarfile.SYMTYPE, '../outside'
                tar.addfile(entry)
            with self.assertRaises(ValueError):
                q.contents(file, self.job)

    def test_daily_guard_counts_only_training_contracts(self):
        folder = self.root / 'attempt-x'
        folder.mkdir()
        lease = folder / 'lease.json'
        now = 100000
        for label in ('another-project', 'trace7-neural-job'):
            lease.write_text(json.dumps(dict(label=label, id=12, deadline=now, submitted=now-3600, rate=.5)))
            if label.startswith('trace7'):
                with self.assertRaises(RuntimeError):
                    v.day_reservation(self.root.parent, now, 1440, .75)
                self.assertAlmostEqual(v.day_reservation(self.root.parent, now, 60, .4), 3.4001)
            else:
                self.assertEqual(v.day_reservation(self.root.parent, now, 1440, .75), 19.25)
