import unittest

import numpy as np

from click_order import KINDS, labels, windows


def table(sequences):
    data = []
    for i, seq in enumerate(sequences):
        for kind in seq:
            data.append((2*len(data)+1, i//2, i%2+1, kind))
    return np.array(data, np.int64).reshape(-1, 4)


class ClickOrderTest(unittest.TestCase):
    def test_strictly_later_reversed_and_repeated_kinds(self):
        events = table([[5, 1, 2, 1, 2], [5, 2, 1, 2, 1], [5, 2, 1, 1, 2]])
        first, y, stats = labels(events)
        np.testing.assert_array_equal(first, [1, 11, 21])
        want = np.zeros((3, KINDS))
        want[0, 1:3] = [2/np.sqrt(20), -2/np.sqrt(20)]
        want[1] = -want[0]
        np.testing.assert_allclose(y, want, atol=1e-7)
        self.assertEqual((stats['matched'], stats['nonzero'], stats['varying']), (3, 2, 1))

    def test_control_for_first_kind_and_exact_followup_counts(self):
        events = table([[4, 2, 3], [4, 2, 3], [4, 3, 2], [5, 3, 2], [4, 3, 2, 2],
                        [4], [4, 9], [4, 2, 2], [4, 2, 2]])
        first, y, stats = labels(events)
        self.assertEqual(len(first), 9)
        self.assertEqual(stats['nonzero'], 3)
        np.testing.assert_allclose(y[0], y[1])
        np.testing.assert_allclose(y[2], -2*y[0])
        self.assertFalse(y[3:].any())
        self.assertFalse(y.sum(0).any())
        self.assertEqual(stats, labels(events.copy())[2])
        events[-1, -1] += 1
        self.assertNotEqual(stats['sha256'], labels(events)[2]['sha256'])

    def test_matches_scalar_reference_even_with_skipped_rounds(self):
        rng = np.random.default_rng(1272)
        events = table([rng.integers(1, 4, size=rng.integers(1, 9)) for _ in range(2000)])
        events[:, 2] *= 3
        first, y, stats = labels(events)
        start, groups = windows(events)
        self.assertGreater(stats['nonzero'], 200)
        self.assertEqual(len(first), 2000)
        raw = np.zeros_like(y, dtype=np.float64)
        for j, seq in enumerate(np.split(events[:, 3], start[1:])):
            t = np.arange(len(seq)-1, dtype=float)
            if len(t) > 1:
                ramp = t.mean()-t
                raw[j] = np.bincount(seq[1:], ramp/np.linalg.norm(ramp), minlength=KINDS)
        for ids in groups.values():
            raw[ids] -= raw[ids].mean(0)
        np.testing.assert_allclose(y, raw, atol=2e-7)

    def test_missing_events_and_invalid_inputs(self):
        first, y, stats = labels(table([]))
        self.assertEqual((len(first), y.shape, stats['roots']), (0, (0, KINDS), 0))
        x = table([[2, 3], [1, 4], [8]])
        for bad in (x.astype(np.float32), x[:, :3], x[::-1]):
            with self.assertRaises(ValueError):
                labels(bad)
        for r, c, value in [(1, 0, 1), (2, 1, 2), (3, 2, 0), (4, 3, 0), (4, 3, KINDS)]:
            bad = x.copy()
            bad[r, c] = value
            with self.assertRaises(ValueError):
                labels(bad)


if __name__ == '__main__':
    unittest.main()
