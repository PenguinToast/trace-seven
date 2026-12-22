"""E1409. Check information boundaries, allocation balance and paired gains."""
from itertools import permutations, product
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import depth_budget as study


class Budget(unittest.TestCase):
    def test_allocations_match_all_orders_at_fixed_budget(self):
        # Draw labels are distinguishable. Compare the compact design with
        # all 120 equally likely permutations of held and simulated paths.
        gap = np.zeros((5, 1, 3))
        gap[:, 0, 0] = np.arange(5)/8
        gap[:, 0, 1] = np.arange(5)**2/16
        gap[:, 0, 2] = [-1, 0, 1, 1, 0]
        for depth, count in enumerate((5, 60, 30)):
            x, y = study.design(gap, depth)
            self.assertEqual(len(x), count)
            expected = []
            for held, *pool in permutations(range(5)):
                paths = pool[:4-depth]
                extended = paths[:depth]
                row = [gap[held, 0, 2], np.mean(gap[paths, 0, 0])]
                if depth:
                    row.append(np.mean(gap[extended, 0, 1]-gap[extended, 0, 0]))
                expected.append(row)
            actual = np.column_stack([y, x[:, 0]]).tolist()
            self.assertEqual(sorted(expected), sorted(actual*(120//count)))
        with self.assertRaises(ValueError):
            list(study.allocations(3))

    def test_shared_noise_cannot_supply_its_own_win(self):
        # Within a draw both forecasts reveal the outcome perfectly. Across
        # draws they carry no signal, so even a perfect rule gains nothing.
        flips = np.array(list(product((-1., 1.), repeat=5))).T
        gap = np.stack([.5*flips, flips, flips], axis=-1)
        for depth in range(3):
            x, y = study.design(gap, depth)
            _, win, reduction = study.score(x.sum(-1), y)
            self.assertAlmostEqual(win.mean(), 0.)
            self.assertAlmostEqual(reduction.mean(), -(x.sum(-1)**2).mean())

    def test_later_increment_and_disjoint_registrations(self):
        ids = np.tile(np.arange(430), 4)
        slots = np.repeat(np.arange(4), 430)
        active = np.ones(len(ids), bool)
        held = ids % 3 == 0
        # Half the held positions have no fork. At the others the second
        # round always favors B. The first forecast is exactly tied there.
        active[held & (slots < 2)] = False
        gap = np.zeros((5, len(ids), 3))
        gap[:, active, 1:] = [-.5, -1.]
        gap[:, ~held, 0] = np.where(ids[~held] % 2, .25, -.25)
        # A first-round signal plus the increment reconstructs the second.
        result = study.compare(ids, slots, active, gap)
        self.assertEqual(result['eligible'], 288)
        self.assertEqual(result['breadth']['switch_rate'], 0.)
        for mode in ('mixed', 'depth'):
            item = result[mode]
            np.testing.assert_allclose(item['coefficients'], [2., 2.])
            self.assertEqual(item['changed'], .5)
            for baseline in ('versus_breadth', 'versus_first_only'):
                self.assertEqual(item[baseline]['points']['interval95'], [50., 50.])
                np.testing.assert_allclose(item[baseline]['points']['by_learner'], [0., 0., 100., 100.])
                self.assertAlmostEqual(item[baseline]['mse_reduction']['mean'], .5)
        gap[:, held, 2] *= -1
        other = study.compare(ids, slots, active, gap)
        self.assertEqual(other['depth']['coefficients'], result['depth']['coefficients'])
        self.assertEqual(other['depth']['versus_breadth']['points']['mean'], -50.)
        gap[:, 0, 1] = .2
        with self.assertRaisesRegex(ValueError, 'absent forks'):
            study.compare(ids, slots, active, gap)


if __name__ == '__main__':
    unittest.main()
