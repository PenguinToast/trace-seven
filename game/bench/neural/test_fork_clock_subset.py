"""E1411. A stopped clock can never become an ordinary endpoint or lose its sibling."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_clock_subset as subset
import fork_strength as s
from test_fork_strength import fields


class PartialClocks(unittest.TestCase):
    def test_missing_and_restarted_devices(self):
        a, b = s.JOBS
        selected = dict(updates=dict.fromkeys(s.LANES, 230), checkpoints={'lane0': 'x', 'lane1': 'y'})
        windows = {a: dict(chosen=None, resumed=True, limit=9600),
                   b: dict(chosen=selected, resumed=False, limit=9500)}
        self.assertEqual(subset.eligible(windows, s.JOBS), (b,))
        with self.assertRaises(ValueError):
            subset.eligible({b: windows[b]}, s.JOBS)
        windows[b]['resumed'] = True
        with self.assertRaises(ValueError):
            subset.eligible(windows, s.JOBS)
        windows[b]['resumed'] = False
        del selected['checkpoints']['lane1']
        with self.assertRaises(ValueError):
            subset.eligible(windows, s.JOBS)

    def test_crossover_when_a_single_clock_is_missing(self):
        a, b = s.JOBS
        base, zero, one = fields()
        def stage(rows, age):
            return {j: {(lane, 0 if not age else s.ROUNDS): grid[lane, age] for lane in s.LANES}
                    for j, grid in rows.items()}
        stages = dict(parent=stage(base, 0), ordinary=stage(base, 120),
                      wave0=stage(zero, 120), wave1=stage(one, 120))
        self.assertEqual(subset.join(stages), s.combine(base, [zero, one], 120))
        del stages['wave0'][a]
        groups = subset.join(stages)
        self.assertEqual(list(groups['paired']), [b])
        self.assertEqual(tuple(groups['single']), s.JOBS)
        self.assertIs(groups['paired'][b]['lane1', 0], one[b]['lane1', 120])
        changed = deepcopy(stages)
        del changed['wave1'][b]['lane1', s.ROUNDS]
        with self.assertRaises(ValueError):
            subset.join(changed)
        stages['wave0'][b]['lane0', s.ROUNDS]['games'][42].winners['hard', 'hard'] = 'corp'
        with self.assertRaisesRegex(ValueError, 'opening or control'):
            subset.join(stages)

    def test_only_common_deals_and_rates(self):
        a, b = s.JOBS
        zero = np.zeros((2, 144))
        one = np.ones_like(zero)
        half = np.stack([one[0], zero[0]])
        weights = np.eye(144)[[0, 1]]
        def compare(left, right):
            return subset.contrast(left, right, weights, weights)
        # A has stronger controls. It cannot contribute to a B-only difference.
        result = compare({b: half}, {a: one, b: zero})
        self.assertEqual((result['learners'], result['openings']), (2, 144))
        self.assertEqual(result['paired95'], [50., 50.])
        self.assertEqual(result['by_seed'], {'2017': 100., '2039': 0.})
        self.assertEqual(result['by_rate'], {'6e-06': 100., '3e-06': 0.})
        self.assertIsNone(compare({b: half}, {a: one}))
        full = compare({b: half, a: zero}, {a: one, b: zero})
        original = s.effect(np.concatenate([-one, half]), weights)
        self.assertEqual({k: full[k] for k in original}, original)
        self.assertEqual(full['pp'], -25.)


if __name__ == '__main__':
    unittest.main()
