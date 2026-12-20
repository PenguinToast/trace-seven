"""Reject cross-game aliases and inputs that cannot carry the frame header."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import frame_scatter as scatter


class Addresses(unittest.TestCase):
    def test_same_deal_can_have_two_different_histories(self):
        both = [dict(i=431, side=s) for s in ('runner', 'corp')]
        self.assertEqual(scatter.address(both, 432), [863, 862])
        for bad, count in ((both[:1]*2, 432), (both, 431), (both, 16385),
                           ([dict(i=-1, side='runner')], 432), ([], 432)):
            with self.assertRaisesRegex(ValueError, 'Invalid game seat'):
                scatter.address(bad, count)

    def test_shrinking_frames_reuse_the_same_allocation(self):
        for b, a in ((160, 32), (192, 64)):
            for n in range(1, 385):
                key = scatter.bucket(n, b, a, compact=True)
                for shape in scatter.layouts(key):
                    self.assertEqual(scatter.bucket(*shape, compact=True), key)
        self.assertEqual(scatter.layouts((384, 160, 32))[1][0], 257)

    def test_exclude_cold_calls_and_require_same_behavior_and_batch_counts(self):
        evidence = dict(behavior=scatter.E661['a'][0], dynamic=0, answers='same')
        rows = []
        for i, seconds in enumerate([30., 10., 5., 4., 2., 3.]):
            method = 'reference' if i in (1, 2, 5) else 'captured'
            rows.append(dict(arm='a', iteration=i//2, implementation=method, evidence=evidence, ordered=7,
                             bands={'4': dict(calls=2, rows=7, seconds=seconds)}, wall_s=seconds))
        self.assertEqual(scatter.summarize(rows)['warm'], dict(reference=4., captured=3., saved=.25))
        for bad in (rows[:-2], rows[:2]+rows[3:4]+rows[2:3]+rows[4:],
                    rows[:-1]+[dict(rows[-1], evidence=dict(evidence, answers='changed'))],
                    rows[:-1]+[dict(rows[-1], bands={'4': dict(calls=3, rows=7, seconds=3.)})]):
            with self.assertRaises(ValueError):
                scatter.summarize(bad)

    def test_header_occupies_unused_slot_bits_even_at_max_address(self):
        batch = [dict(i=16383, side='runner'), dict(i=0, side='corp')]
        slots = scatter.address(batch, 16384)
        prefix = scatter.np.array(slots, dtype='<i8').view('<i2')
        prefix[1:4] = 2, 192, 64
        self.assertEqual(prefix[::4].tolist(), slots)
        self.assertEqual(prefix[1:4].tolist(), [2, 192, 64])


if __name__ == '__main__':
    unittest.main()
