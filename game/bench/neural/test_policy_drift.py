"""Synthetic CPU checks for E437. No PyTorch, archived models or game data."""
from io import BytesIO
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from zipfile import ZipFile

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import policy_drift as drift


def pair():
    base = np.array([3., -5.], dtype='<f4')
    yield None, 0, {'input': base}
    for step in range(1, 41):
        yield 1, step, {'input': base+np.array([step, 0], dtype='<f4')}
        yield 2, step, {'input': base+np.array([0, 2*step], dtype='<f4')}


class PolicyDriftTest(unittest.TestCase):
    def test_orthogonal_lanes_and_uniform_tail(self):
        points, group, _ = drift.gather(pair(), [1, 2])
        self.assertEqual(group['length'], [1., 2.]*40)
        self.assertEqual(group['matched_step_cos'], [0.]*40)
        self.assertEqual(group['adjacent_cos'], [1.]*78)
        np.testing.assert_array_equal(points[0]['tail8'], [39.5, -5.])
        report = drift.compare(points)
        self.assertEqual(report['0-40']['pair_cos'], [0.])
        self.assertEqual(report['16-40']['length'], [24., 48.])
        self.assertEqual(report['tail8-40']['length'], [3.5, 7.])
        self.assertAlmostEqual(report['0-40']['center_length'], 2000**.5)
        self.assertAlmostEqual(report['0-40']['rms_spread'], report['pair_distance40'][0]/2)

    def test_reject_missing_or_reordered_updates(self):
        records = list(pair())
        for broken in (records[1:], records[:-1], records[:3]+records[4:], records[:2]+records[1:]):
            with self.assertRaisesRegex(ValueError, 'training step'):
                drift.gather(broken, [1, 2])

    def test_shared_storage_offsets_and_excluded_heads(self):
        # Four GRU tensors in the real checkpoints alias a single storage.
        layout = [('history.weight', (2, 2), 0, 6, 0), ('history.bias', (2,), 0, 6, 4)]
        with ZipFile(BytesIO(), 'w') as z:
            z.writestr('data/0', np.arange(6, dtype='<f4').tobytes())
            excluded = [(prefix+'weight', (1,), 1, 1, 0) for prefix in ('belief.', 'effects.', 'value.')]
            result = drift.tensors(z, '', layout+excluded)
            self.assertEqual(list(result), ['history.weight', 'history.bias'])
            np.testing.assert_array_equal(result['history.bias'], [4, 5])
            np.testing.assert_array_equal(result['history.weight'], [[0, 1], [2, 3]])
            with self.assertRaisesRegex(ValueError, 'storage size'):
                drift.tensors(z, '', [('policy', (2,), 0, 2, 0)])
            z.writestr('data/1', np.array([np.nan], dtype='<f4').tobytes())
            with self.assertRaisesRegex(ValueError, 'Nonfinite'):
                drift.tensors(z, '', [('policy', (1,), 1, 1, 0)])

    def test_reject_unverified_source_before_reading_members(self):
        with TemporaryDirectory() as tmp:
            attempt = Path(tmp)/drift.SOURCE/'attempt-fake'
            attempt.mkdir(parents=True)
            (attempt/'curve-a.tar.gz').write_bytes(b'not even a gzip')
            with self.assertRaisesRegex(ValueError, 'Wrong E398 archive'):
                next(drift.checkpoints(Path(tmp), 'curve-a'))


if __name__ == '__main__':
    unittest.main()
