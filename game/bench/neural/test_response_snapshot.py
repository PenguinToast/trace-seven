"""Sparse response publications must be restartable without old generations."""
from contextlib import chdir
from io import BytesIO
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from response_plan import canonical, digest, ROUNDS
from response_restore import history
from response_snapshot import response_snapshot


class ResponseSnapshot(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.name = 'response-a0-b0'
        self.job = dict(name=self.name, outputs=['.neural/'+self.name],
                        args=['.neural/response-source/bench/neural/queue_response.py', 'a0', 'b0'])
        self.output = Path(self.job['outputs'][0])
        self.output.mkdir(parents=True)
        Path('reports').mkdir()
        (Path('reports')/(self.name+'.log')).write_bytes(b'worker log')
        self.archive = Path('snapshot.tar.gz')

    def update(self, i, *, committed=True):
        for suffix in ('.json', '.audit.json', '.choices.json'):
            (self.output/f'{i:04d}{suffix}').write_bytes(canonical([i, suffix]))
        raw = f'optimizer and weights {i}'.encode()
        (self.output/f'{i:04d}.pt').write_bytes(raw)
        if committed:
            (self.output/f'{i:04d}.response.json').write_bytes(canonical(dict(index=i, checkpoint=digest(raw))))

    def test_prefix_excludes_inflight_update_and_old_weights(self):
        self.update(0)
        self.update(1)
        self.update(2, committed=False)
        frozen = response_snapshot(self.job, False, 0)
        self.assertEqual(frozen, dict(count=2, sha256=digest(self.archive.read_bytes())))
        out = Path('prefix')
        out.mkdir()
        history(self.archive, self.name, 2, out)
        expected = {p.name: p.read_bytes() for p in self.output.iterdir()
                    if not p.name.startswith('0002') and p.name != '0000.pt'}
        self.assertEqual({p.name: p.read_bytes() for p in out.iterdir()}, expected)
        self.assertEqual(response_snapshot(self.job, False, 2), dict(count=2))
        with self.assertRaises(ValueError):
            response_snapshot(self.job, True, 2)

    def test_terminal_after_last_partial_republishes_even_with_old_weights_retired(self):
        for i in range(ROUNDS):
            self.update(i)
        partial = response_snapshot(self.job, False, ROUNDS-1)
        for i in range(ROUNDS-1):
            (self.output/f'{i:04d}.pt').unlink()
        final = response_snapshot(self.job, True, ROUNDS)
        self.assertEqual(final, partial)
        out = Path('final')
        out.mkdir()
        history(self.archive, self.name, ROUNDS, out)
        self.assertEqual([p.name for p in out.glob('*.pt')], [f'{ROUNDS-1:04d}.pt'])
        self.assertEqual(len(list(out.glob('*.response.json'))), ROUNDS)

    def test_retirement_rechecks_all_originals_and_keeps_the_verified_tip(self):
        from response_retire import retire
        for i in range(4):
            self.update(i)
        pins = [digest((self.output/f'{i:04d}.response.json').read_bytes()) for i in range(3)]
        def retained():
            return sorted(p.stem for p in self.output.glob('*.pt'))
        (self.output/'0001.pt').write_bytes(b'changed')
        with self.assertRaises(ValueError):
            retire(self.name, pins)
        self.assertEqual(retained(), ['0000','0001','0002','0003'])
        self.update(1)
        with self.assertRaises(ValueError):
            retire(self.name, [*pins[:2],'0'*64])
        self.assertEqual(retained(), ['0000','0001','0002','0003'])
        self.assertEqual(retire(self.name, pins)['files'], 2)
        self.assertEqual(retire(self.name, pins)['files'], 0)
        self.assertEqual(retained(), ['0002','0003'])
        self.assertEqual(len(list(self.output.glob('*.response.json'))), 4)
        self.assertEqual(response_snapshot(self.job, False, 3)['count'], 4)

    def test_changed_tip_and_missing_generations_cannot_be_published(self):
        self.update(0)
        (self.output/'0000.pt').write_bytes(b'changed')
        with self.assertRaises(ValueError):
            response_snapshot(self.job, False, 0)
        self.update(0)
        with self.assertRaises(ValueError):
            response_snapshot(self.job, False, 2)
        self.update(2)
        with self.assertRaises(ValueError):
            response_snapshot(self.job, False, 0)

    def test_only_the_requested_job_and_prefix_can_restore(self):
        self.update(0)
        self.update(1)
        response_snapshot(self.job, False, 0)
        for name, count in ((self.name, 1), (self.name, 3), ('response-b1-b0', 2)):
            with self.subTest(name=name, count=count), TemporaryDirectory() as tmp:
                with self.assertRaises(ValueError):
                    history(self.archive, name, count, Path(tmp))

    def test_reject_untrusted_extra_members_even_after_a_valid_prefix(self):
        self.update(0)
        self.update(1)
        response_snapshot(self.job, False, 0)
        for extra in ('0000.pt', '0001.response.json', '0002.json', '../../outside'):
            with self.subTest(extra=extra), TemporaryDirectory() as tmp:
                altered = Path(tmp)/'altered.tar.gz'
                with tarfile.open(self.archive, 'r:gz') as source, tarfile.open(altered, 'w:gz') as target:
                    for item in source:
                        target.addfile(item, source.extractfile(item))
                    item = tarfile.TarInfo(self.output.as_posix()+'/'+extra)
                    item.size = 1
                    target.addfile(item, BytesIO(b'x'))
                with self.assertRaisesRegex(ValueError, 'response member'):
                    history(altered, self.name, 2, Path(tmp))
                self.assertFalse(Path('outside').exists())
