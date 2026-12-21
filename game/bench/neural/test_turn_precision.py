"""Check move-value comparisons and independent sampling units."""
from itertools import product
import unittest

from turn_precision import moments, observations, summarize


class PrecisionTest(unittest.TestCase):
    def test_margin_conversion_terminal_win_and_symmetric_swap(self):
        self.assertEqual(moments([1, 1, 1], [2]*4),
                         dict(signal=1, mean_square=1, alignment=1, four=-1, limit=-1, reducible=0))
        self.assertEqual(moments([-1, 0, 1], [2, 1, 0, -1]), moments([1, 0, -1], [-2, -1, 0, 1]))
        self.assertEqual(moments([0, 0, 0], [1]*4)['limit'], .25)

    def test_infinite_draw_estimate_drops_row_column_and_interaction_noise(self):
        # Exact enumeration over two independent worlds and two reply seeds.
        # A same-world product would fail even for an unbiased forecast.
        rows = []
        for a, b, c, d in product((-1, 1), repeat=4):
            values = [.5 + .25*(x+y+x*y) for x in (a,b) for y in (c,d)]
            rows.append(moments([0, 0, 1], values))
        def avg(key):
            return sum(x[key] for x in rows)/len(rows)
        self.assertAlmostEqual(avg('mean_square'), .25**2)
        self.assertAlmostEqual(avg('limit'), .25**2 - .5/3)
        self.assertGreater(avg('reducible'), 0)
        self.assertAlmostEqual(avg('four')-avg('limit'), avg('reducible'))

    def test_no_root_is_zero_and_pairs_are_clustered(self):
        data = observations(dict(root=None), [{'-1':dict(winner='runner')}]*3, None)
        self.assertTrue(all(x == 0 for row in data.values() for x in row.values()))
        result = summarize([(i, dict(four=x)) for i in [0, 1] for x in [1., -1.]])
        self.assertEqual(result['openings'], 2)
        self.assertEqual(result['estimates']['four']['interval95'], [0., 0.])
        with self.assertRaises(ValueError):
            moments([1, 1], [1, 1, 1])
