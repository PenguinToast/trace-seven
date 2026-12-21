"""Offline package integrity, scheduling and isolation from existing response runs."""
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mixed_control_package as package
from response_plan import canonical, digest


class MixedPackageTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory())).resolve()/'mixed'
        self.plan = dict(smoke=False, jobs=package.jobs(), lanes=package.lanes())
        original = {'origins.json': b'parents', 'a1.pt': b'runner 1', 'b0.pt': b'runner 2',
                    'source/bench/neural/response_worker.py': b'original worker'}
        self.payload = dict(original)
        self.payload.update({path: path.encode() for path in package.ADDITIONS})
        self.payload['mixed.json'] = canonical(self.plan)

        def pin(files):
            return digest(canonical({path: digest(raw) for path, raw in files.items()}))

        self.enterContext(patch.object(package, 'ORIGINAL', pin(original)))
        self.enterContext(patch.object(package, 'INPUTS', pin(self.payload)))

    def write(self, root, smoke=False):
        self.assertIs(smoke, False)
        for name, raw in self.payload.items():
            path = root/name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(raw)

    def test_four_new_jobs_and_complementary_pairs(self):
        self.assertEqual(package.lanes(), [['mixed-a0-0', 'mixed-a0-1'], ['mixed-b1-1', 'mixed-b1-0']])
        assignments = [(j['origin'], j['replicate']) for j in package.jobs()]
        self.assertEqual(assignments, [('a0', 0), ('b1', 1), ('a0', 1), ('b1', 0)])
        with patch.object(package, 'ORDER', package.ORDER[:3]+package.ORDER[:1]):
            with self.assertRaisesRegex(ValueError, 'duplicated'):
                package.jobs()

    def test_both_original_and_additional_files_are_required_byte_for_byte(self):
        self.write(self.root)
        self.assertEqual(package.schedule(self.root), self.plan)
        with self.assertRaisesRegex(ValueError, 'response inputs'):
            package.inspect(self.root, smoke=True)
        for path, original in self.payload.items():
            with self.subTest(path=path):
                target = self.root/path
                target.write_bytes(original+b' ')
                with self.assertRaisesRegex(ValueError, 'Changed mixed' if path in package.ADDITIONS else 'response inputs'):
                    package.inspect(self.root)
                target.write_bytes(original)
        (self.root/'stale.pt').write_bytes(b'old training')
        with self.assertRaisesRegex(ValueError, 'response inputs'):
            package.inspect(self.root)

    def test_staging_never_replaces_an_existing_package_or_publishes_a_failed_build(self):
        with patch.dict(os.environ, CUDA_VISIBLE_DEVICES='-1'):
            with patch.object(package, '_assemble', self.write):
                self.assertEqual(package.stage(self.root), package.inspect(self.root))
            marker = self.root/'active-run'
            marker.write_bytes(b'in use')
            with patch.object(package, '_assemble') as assemble:
                with self.assertRaisesRegex(ValueError, 'new mixed package'):
                    package.stage(self.root)
                assemble.assert_not_called()
            self.assertEqual(marker.read_bytes(), b'in use')
            other = self.root.with_name('other')
            self.payload['mixed.json'] = b'changed'
            with patch.object(package, '_assemble', self.write):
                with self.assertRaisesRegex(ValueError, 'Changed mixed'):
                    package.stage(other)
            self.assertFalse(other.exists())
            self.assertEqual(list(self.root.parent.iterdir()), [self.root])

    def test_reject_device_visible_staging(self):
        with patch.dict(os.environ, CUDA_VISIBLE_DEVICES='0'), patch.object(package, '_assemble') as assemble:
            with self.assertRaisesRegex(ValueError, 'CPU operator'):
                package.stage(self.root)
            assemble.assert_not_called()


if __name__ == '__main__':
    unittest.main()
