"""Exercise E542 online retirement against the ordinary receipt and TS checks."""
from contextlib import chdir
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import checkpoint_window as window
import cloud_queue
import queue_curve
import queue_pack
import span_window as span
import test_panel_pair_proof
import test_window_archive


class SpanWindow(unittest.TestCase):
    # Use the E449 fixtures, including their provisional and disputed round.
    commit = test_window_archive.WindowTests.commit
    panels = test_window_archive.WindowTests.panels

    def setUp(self):
        self.enterContext(chdir(self.enterContext(tempfile.TemporaryDirectory())))
        Path('reports').mkdir()
        self.worker('span-a', 'e534')

    def worker(self, name, build):
        self.root = Path('.neural')/name
        root = self.root.as_posix()
        self.job = dict(name=name, outputs=[root, root+'-controls'],
                        args=['.neural/bounded-ab-source/bench/neural/native_trial.py', root,
                              '--window-curve', '240', '--scratch', f'.neural/study/{name}/parent.pt',
                              '--past', '.neural/long-d/horizon-past.pt', '--exe', '.neural/progress-'+build])
        self.sha = sha256(span.encode(self.job)).hexdigest()
        self.lanes = [self.root/f'lane{i}' for i in range(2)]
        for lane in self.lanes:
            lane.mkdir(parents=True)
            (lane/'args.json').write_bytes(b'{}')
            (self.root/(lane.name+'-workload.json')).write_bytes(lane.name.encode())
            (self.root/(lane.name+'.log')).write_bytes(b'log')
        for name in ('scratch.pt', 'experiment.json', 'queue.json'):
            (self.root/name).write_bytes(b'{}')
        controls = Path(root+'-controls')/'dev'
        controls.mkdir(parents=True)
        for i in range(4):
            (controls/f'{i:064d}.json').write_bytes(b'{}')
        Path('reports', self.job['name']+'.log').write_bytes(b'log')
        self.target = Path('snapshot.tar.gz')

    def freeze(self, complete=False, previous=0, **limits):
        result = span.native_snapshot(self.job, complete, previous, vars(queue_pack), **limits)
        self.assertEqual(window.digest(self.target), result['sha256'])
        saved = span.validate(self.target, self.job, terminal=complete, **limits)
        self.assertEqual((saved['count'], saved['job_sha256']), (result['count'], self.sha))
        return saved

    def opening(self):
        # Real worker proof with exact choice counts and both PPO passes.
        fixture = test_panel_pair_proof.PanelProof()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        row = fixture.commit()
        folder = self.lanes[0]
        for path in fixture.root.iterdir():
            (folder/path.name).write_bytes(path.read_bytes())
        row['identity'] = dict(initial=window.digest(self.root/'scratch.pt'),
                               experiment=window.digest(self.root/'experiment.json'),
                               workload=window.digest(self.root/'lane0-workload.json'))
        (folder/'0000.ready.json').write_bytes(span.encode(row))
        return folder, 0, fixture.spec, row

    def test_live_retirement_while_reviewing_fresh_or_restored_learner(self):
        args = self.opening()
        self.commit(1)
        first = self.freeze()
        for i in range(2, 7):
            self.commit(i)
        next_window = self.freeze(previous=2)
        weight = self.root/'lane0/0000.pt'
        self.assertNotIn('lane0/0000.pt', first['omitted'])
        self.assertIn('lane0/0000.pt', next_window['omitted'])
        with span.scope(), patch.dict(os.environ, TRACE7_WINDOW_JOB_SHA256=self.sha):
            expected = queue_curve._round(*args)[1]
            with span.locked(self.root):
                (self.root/'retired.span').write_bytes(span.encode(next_window))
                weight.unlink()  # Other eligible weights still present after interruption.
            self.assertEqual(queue_curve._round(*args)[1], expected)
            self.assertEqual(self.freeze(previous=2), next_window)
            with tarfile.open(self.target) as archive:
                self.assertFalse(any(p.endswith(('retired.span', '.lock')) for p in archive.getnames()))
            raw = span.encode(first)
            (self.root/'window.json').write_bytes(raw)
            review = window.reviewer(self.root, sha256(raw).hexdigest(), rounds=240, mid=120, job_sha256=self.sha)
            self.assertEqual(review(*args)[1], expected)
            (self.root/'window.json').write_bytes(raw+b' ')
            with self.assertRaisesRegex(ValueError, 'original span restore'):
                review(*args)
            (self.root/'window.json').write_bytes(raw)
            (self.root/'lane0/0000.choices.json').write_bytes(b'[]')
            with self.assertRaises(ValueError):
                review(*args)
            with self.assertRaisesRegex(ValueError, 'committed evidence'):
                self.freeze()

    def test_loss_must_be_authorized_by_exact_prefix_and_job(self):
        for j in range(5):
            self.commit(j)
        saved = self.freeze()
        retired = self.root/'retired.span'
        (self.root/'lane0/0001.pt').unlink()
        with self.assertRaisesRegex(ValueError, 'unexpected model'):
            self.freeze()
        for altered in (dict(saved, terminal=True), dict(saved, job_sha256='0'*64),
                        dict(saved, omitted={}), dict(saved, markers={}), dict(saved, count=6)):
            retired.write_bytes(span.encode(altered))
            with self.assertRaises(ValueError):
                self.freeze()
        retired.write_bytes(span.encode(saved))
        self.assertEqual(self.freeze(), saved)
        # A newer local commit cannot authorize removing the archived tip.
        self.commit(5)
        self.commit(6)
        (self.root/'lane0/0002.pt').unlink()
        with self.assertRaisesRegex(ValueError, 'unexpected model'):
            self.freeze(previous=5)

    def test_restored_omissions_survive_online_retirement_and_new_frontier(self):
        for j in range(5):
            self.commit(j)
        original = self.freeze()
        raw = span.encode(original)
        (self.root/'window.json').write_bytes(raw)
        for name in original['omitted']:
            (self.root/name).unlink()
        with span.scope():
            self.assertEqual(window.checked(self.root, sha256(raw).hexdigest(), rounds=240, mid=120,
                                            job_sha256=self.sha), original)
        with self.assertRaises(ValueError):
            window.retention(5, rounds=240, mid=120)
        for j in range(5, 8):
            self.commit(j)
        newer = self.freeze(previous=5)
        (self.root/'retired.span').write_bytes(span.encode(newer))
        for name in newer['omitted'].keys() - original['omitted'].keys():
            (self.root/name).unlink()
        self.commit(8)
        self.assertEqual(self.freeze(previous=8)['count'], 9)
        (self.root/'lane0/0001.retry.json').write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'committed evidence'):
            self.freeze()

    def test_pilot_does_not_relax_full_job_validation(self):
        for i in range(8):
            self.commit(i)
        self.panels()
        self.assertEqual(len(self.freeze(True, rounds=4, mid=1)['omitted']), 4)
        with self.assertRaisesRegex(ValueError, 'Incomplete terminal'):
            span.validate(self.target, self.job, terminal=True)
        for name in ('span-c', 'window-a'):
            with self.assertRaisesRegex(ValueError, 'span job'):
                span.validate(self.target, dict(self.job, name=name))
        with self.assertRaisesRegex(ValueError, 'span job'):
            span.validate(self.target, dict(self.job, args=[*self.job['args'][:3], '40']))
        self.assertTrue({'lane0/0119.pt', 'lane1/0118.pt'} <= span.retention(239))
        with self.assertRaises(ValueError):
            span.retention(481)

    def test_isolated_cloud_loader_freezes_only_the_pinned_span_transport(self):
        self.check_cloud_loader(span)

    def test_range_snapshots_share_the_protocol_but_not_job_scope(self):
        original = self.job
        self.worker('range-b', 'e599')
        validator = cloud_queue.window_validator(self.job)
        self.assertTrue(cloud_queue.span_job(self.job))
        self.assertEqual(validator.NAMES, ('range-a', 'range-b'))
        self.assertEqual(span.NAMES, ('span-a', 'span-b'))
        self.check_cloud_loader(validator)
        with self.assertRaisesRegex(ValueError, 'span job'):
            span.validate(self.target, self.job)
        with self.assertRaisesRegex(ValueError, 'span job'):
            validator.validate(self.target, original)

    def check_cloud_loader(self, validator):
        for name in ('checkpoint_window.py', 'window_archive.py', 'span_window.py', 'queue_pack.py'):
            Path(name).write_bytes((HERE/name).read_bytes())
        for i in range(3):
            self.commit(i)
        wrapper = cloud_queue.window_loader(self.job)
        code = wrapper + "print(json.dumps(native_snapshot(json.loads(sys.argv[1]), False, 0, runpy.run_path('queue_pack.py'))))"
        result = json.loads(subprocess.check_output([sys.executable, '-IBc', code, json.dumps(self.job)]))
        self.assertEqual(result, dict(count=3, sha256=window.digest(self.target)))
        expected = validator.validate(self.target, self.job, terminal=False)
        self.assertEqual(cloud_queue.window_manifest(self.target, self.job, False),
                         (3, sha256(span.encode(expected)).hexdigest()))
        Path('span_window.py').write_bytes(b'changed')
        with self.assertRaises(subprocess.CalledProcessError) as caught:
            subprocess.check_output([sys.executable, '-IBc', wrapper], stderr=subprocess.STDOUT)
        self.assertIn(b'Window packer changed', caught.exception.output)

    def test_all_480_receipts_and_large_registration_schedule(self):
        with (self.root/'lane0-workload.json').open('wb') as f:
            f.truncate(100_000_000)
        # Hash the large workload once instead of rereading it for every marker.
        import queue_native
        from functools import cache
        with patch.object(queue_native, 'digest', cache(queue_native.digest)):
            for j in range(480):
                self.commit(j)
        self.panels(240, 120)
        terminal = self.freeze(True)
        self.assertEqual((terminal['count'], len(terminal['omitted'])), (480, 476))
        with tarfile.open(self.target) as archive:
            self.assertEqual({k.removeprefix('.neural/span-a/') for k in archive.getnames() if k.endswith('.pt')},
                             {'scratch.pt', 'lane0/0119.pt', 'lane1/0119.pt', 'lane0/0239.pt', 'lane1/0239.pt'})


if __name__ == '__main__':
    unittest.main()
