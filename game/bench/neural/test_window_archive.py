"""Exercise sparse backups without importing a trainer or loading checkpoints."""
from contextlib import chdir
from hashlib import sha256
import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest

import checkpoint_window
import queue_native
import queue_pack
import snapshot_delta
import window_archive as archive


class WindowTests(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(tempfile.TemporaryDirectory())))
        self.root = Path('.neural/window-a')
        root = self.root.as_posix()
        self.job = dict(name='window-a', outputs=[root, root+'-controls'],
                        args=['.neural/src/bench/neural/native_trial.py', root, '--window-curve', '40',
                              '--scratch', 'initial', '--past', 'past', '--exe', 'sim'])
        self.lanes = [self.root/f'lane{i}' for i in range(2)]
        for lane in self.lanes:
            lane.mkdir(parents=True)
            (lane/'args.json').write_bytes(b'{}')
            (self.root/(lane.name+'-workload.json')).write_bytes(lane.name.encode())
            (self.root/(lane.name+'.log')).write_bytes(b'log')
        (self.root/'scratch.pt').write_bytes(b'initial')
        (self.root/'experiment.json').write_bytes(b'{}')
        (self.root/'queue.json').write_bytes(b'{}')
        controls = Path(root+'-controls')/'dev'
        controls.mkdir(parents=True)
        for i in range(4):
            (controls/f'{i:064d}.json').write_bytes(b'{}')
        self.cached = (controls/f'{0:064d}.json').as_posix()
        Path('reports').mkdir()
        Path('reports/window-a.log').write_bytes(b'log')
        self.target = Path('snapshot.tar.gz')
        self.small = dict(rounds=4, mid=1)

    def panels(self, rounds=4, mid=1):
        (self.root/'study.json').write_bytes(b'{}')
        for panel in ('direct', f'lane0-{rounds}', f'lane1-{rounds}', f'lane0-{mid}', f'lane1-{mid}'):
            folder = self.root/panel
            folder.mkdir()
            for key in ('plan.json', 'report.json'):
                (folder/key).write_bytes(b'{}')
            for opponent in ('hard', 'medium', 'guarded', 'past'):
                for ext in ('log', 'jsonl'):
                    (folder/f'{opponent}.{ext}').write_bytes(b'{}')

    def commit(self, j):
        lane, i = self.lanes[j%2], j//2
        stem = lane/f'{i:04d}'
        files = {}
        for ext in ('.json', '.choices.json', '.audit.json', '.pt'):
            stem.with_suffix(ext).write_bytes(f'{j}{ext}'.encode())
        if j == 2:
            for tag in ('provisional', 'disputed', 'disputes', 'retry', 'referee'):
                path = stem.with_suffix('.'+tag+'.json')
                path.write_bytes(tag.encode())
                if tag in ('retry', 'referee'):
                    files[path.name] = queue_native.digest(path)
        files.update(queue_native.artifacts(lane, i))
        files['args.json'] = queue_native.digest(lane/'args.json')
        identity = dict(initial=queue_native.digest(self.root/'scratch.pt'),
                        experiment=queue_native.digest(self.root/'experiment.json'),
                        workload=queue_native.digest(self.root/(lane.name+'-workload.json')))
        stem.with_suffix('.ready.json').write_bytes(archive.encode(dict(
            identity=identity, files=files, log=[dict(iteration=i), dict(total_s=.5)])))

    def freeze(self, complete=False, previous=0, *, full=False):
        limits = {} if full else self.small
        stamp = archive.native_snapshot(self.job, complete, previous, vars(queue_pack), **limits)
        self.assertEqual(stamp['sha256'], queue_native.digest(self.target))
        saved = archive.validate(self.target, self.job, terminal=complete, **limits)
        self.assertEqual(saved['count'], stamp['count'])
        expected = checkpoint_window.committed(self.root, stamp['count'], **limits)
        pin = sha256(json.dumps(self.job, sort_keys=True, separators=(',', ':')).encode()).hexdigest()
        self.assertEqual(saved, dict(expected, version=2, terminal=complete, job_sha256=pin))
        return saved

    def test_uneven_restore_then_repack_with_repairs_and_new_tip(self):
        for j in range(5):
            self.commit(j)
        # The next learner has saved its bytes but has not finished its audit.
        (self.lanes[1]/'0002.pt').write_bytes(b'in flight')
        saved = self.freeze()
        with tarfile.open(self.target) as tar:
            names = set(tar.getnames())
            self.assertNotIn('.neural/window-a/lane1/0002.pt', names)
            self.assertNotIn(self.cached, names)
            self.assertIn('.neural/window-a/lane0/0001.retry.json', names)
            self.assertIn('.neural/window-a/experiment.json', names)
            self.assertEqual(tar.extractfile('.neural/window-a/window.json').read(), archive.encode(saved))
        self.assertEqual(set(saved['omitted']), {'lane0/0001.pt'})
        manifest = self.root/'window.json'
        manifest.write_bytes(archive.encode(saved))
        (self.lanes[0]/'0001.pt').unlink()
        for j in range(5, 8):
            self.commit(j)
        self.panels()
        new = self.freeze(True, 5)
        self.assertEqual(len(new['omitted']), 4)
        self.assertEqual(manifest.read_bytes(), archive.encode(saved))
        with tarfile.open(self.target) as tar:
            self.assertIn(self.cached, tar.getnames())
        manifest.write_bytes(archive.encode(dict(saved, job_sha256='0'*64)))
        with self.assertRaisesRegex(ValueError, 'restore commitments'):
            self.freeze(True, 5)
        manifest.write_bytes(archive.encode(saved))
        (self.lanes[0]/'0002.pt').unlink()  # Superseded only after restore.
        with self.assertRaisesRegex(ValueError, 'unexpected model'):
            self.freeze(True, 5)

    def test_full_prefix_is_not_a_terminal_receipt_during_panels(self):
        for j in range(80):
            self.commit(j)
        interim = self.freeze(full=True)
        self.assertEqual(len(interim['omitted']), 76)
        with self.assertRaises(ValueError):
            archive.validate(self.target, self.job, terminal=True)
        self.assertEqual(archive.native_snapshot(self.job, False, 80, vars(queue_pack)), {'count': 80})
        with self.assertRaisesRegex(ValueError, 'Missing restore or evaluation'):
            self.freeze(True, 80, full=True)
        self.panels(40, 16)
        final = self.freeze(True, 80, full=True)
        self.assertEqual(final, dict(interim, terminal=True))
        with tarfile.open(self.target) as tar:
            self.assertEqual({n.removeprefix('.neural/window-a/') for n in tar.getnames() if n.endswith('.pt')},
                             {'scratch.pt', 'lane0/0015.pt', 'lane1/0015.pt', 'lane0/0039.pt', 'lane1/0039.pt'})

    def test_delta_restore_reuses_only_physical_weights(self):
        for j in range(7):
            self.commit(j)
        self.freeze()
        previous = self.target.rename('previous.tar.gz')
        known = snapshot_delta.index([(previous, self.job)])
        self.assertEqual(len(known), 5)
        self.commit(7)
        self.panels()
        final = self.freeze(True, 7)
        delta, restored = Path('wire.gz'), Path('restored.tar.gz')
        stamp = snapshot_delta.pack(self.target, delta, snapshot_delta.known(known), self.job)
        # Both midpoints, lane0's last update and the initial model are unchanged.
        self.assertEqual(stamp['reused'], 4)
        self.assertEqual(stamp['source_sha256'], queue_native.digest(self.target))
        digest = snapshot_delta.restore(delta, restored, known, self.job, stamp)
        self.assertEqual(digest, queue_native.digest(restored))
        self.assertEqual(archive.validate(restored, self.job, terminal=True, **self.small), final)

    def test_cannot_authorize_loss_by_superseding_checkpoint(self):
        for j in range(6):
            self.commit(j)
        with self.assertRaisesRegex(ValueError, 'Incomplete terminal'):
            self.freeze(True)
        for name in ('0001.pt', '0001.provisional.json', '0001.referee.json', '0001.audit.json', 'args.json'):
            with self.subTest(name=name):
                path = self.lanes[0]/name
                old = path.read_bytes()
                path.write_bytes(b'wrong')
                with self.assertRaises(ValueError):
                    self.freeze()
                path.unlink()
                with self.assertRaises(ValueError):
                    self.freeze()
                path.write_bytes(old)
        self.commit(7)
        with self.assertRaisesRegex(ValueError, 'alternating'):
            self.freeze()

    def test_operator_rejects_substitution_unsafe_members_and_extra_evidence(self):
        for j in range(8):
            self.commit(j)
        self.panels()
        saved = self.freeze(True)
        with self.assertRaises(ValueError):
            archive.validate(self.target, dict(self.job, args=self.job['args'][:-1]+['other']), **self.small)
        legacy = self.job['args'].copy()
        legacy[2] = '--ordered-curve'
        with self.assertRaisesRegex(ValueError, 'Expected a window curve'):
            archive.native_snapshot(dict(self.job, args=legacy), True, 8, vars(queue_pack), **self.small)
        with tarfile.open(self.target) as tar:
            original = {m.name: tar.extractfile(m).read() for m in tar}
        for key, replacement in (
                ('window.json', archive.encode(dict(saved, omitted={}))),
                ('window.json', archive.encode(saved)+b'\n'),
                ('lane0/0001.ready.json', original['.neural/window-a/lane0/0001.ready.json']+b' '),
                ('scratch.pt', b'changed'), ('lane1/0000.pt', None), ('lane0/0003.pt', b'bad'),
                ('experiment.json', b'[]'), ('lane0-workload.json', b'other'), ('queue.json', None),
                ('lane1-1/hard.log', None), ('study.json', None), ('direct/plan.json', None),
                ('lane0/0001.pt', b'2.pt'), ('lane0/0001.retry.json', None),
                ('lane1/0001.choices.json', b'bad'), ('lane1/0009.json', b'{}'),
                ('extra.pt', b'bad'), ('bad.json', 'link'), ('../escape.json', b'bad')):
            with self.subTest(key=key, replacement=replacement):
                modified = dict(original)
                modified['.neural/window-a/'+key] = replacement
                with tarfile.open(self.target, 'w:gz') as tar:
                    for name, data in modified.items():
                        if data is None:
                            continue
                        entry = tarfile.TarInfo(name)
                        if data == 'link':
                            entry.type, entry.linkname = tarfile.SYMTYPE, 'scratch.pt'
                            tar.addfile(entry)
                        else:
                            entry.size = len(data)
                            tar.addfile(entry, io.BytesIO(data))
                with self.assertRaises(ValueError):
                    archive.validate(self.target, self.job, terminal=True, **self.small)


if __name__ == '__main__':
    unittest.main()
