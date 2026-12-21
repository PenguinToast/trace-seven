"""E970. Keep credits for a repeated matchup and all rivals together."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from stride_trajectory import RATES, SIDES, allocation, path


KEYS = [('c0', 'r0'), ('c0', 'r1'), ('c1', 'r0'), ('c1', 'r1')]


class TrajectoryTest(unittest.TestCase):
    def test_midpoint_flips_and_redraw(self):
        rows = np.array([[0, 1, 0, 1, 1],   # Retained gain
                         [1, 0, 0, 1, 0],   # Midpoint-only gain
                         [1, 1, 1, 1, 0],   # Late loss
                         [0, 0, 0, 0, 1]])  # Late gain
        data = np.stack([rows, rows])[:, :, None, :]
        score = path(data, KEYS, 'corp')
        self.assertEqual(score['net_wins'], dict(retained=2, midpoint_only=2, new_late=0))
        self.assertEqual(score['stride']['pp'], 25.)
        self.assertEqual(score['late']['pp'], -25.)
        self.assertEqual(score['stride']['omit_own_range_pp'], [0., 50.])
        self.assertNotIn('late', path(data[..., :-1], KEYS, 'runner'))
        # The same weights win on a redraw. No training gain on either course.
        data[:] = [0, 0, 1, 1, 1]
        self.assertEqual(path(data, KEYS, 'runner')['both_courses']['pp'], 0.)

    def test_identical_grids_and_rivals_do_not_inflate_precision(self):
        trials = np.zeros((2, 4, 1, 5), dtype=int)
        trials[:, :3, :, -1] = 1
        one = path(trials, KEYS, 'corp')
        three = path(trials.repeat(3, axis=2), KEYS, 'corp')
        self.assertEqual(one['stride'], three['stride'])
        self.assertAlmostEqual(three['stride']['paired95_pp'][0], 75-1.95996398454*25)

    def test_all_transfer_conditions_must_hold(self):
        trials = np.zeros((2, 4, 3, 5), dtype=int)
        trials[:, :3, :, -1] = 1
        data = {seat: {rate: path(trials, KEYS, seat) for rate in RATES} for seat in SIDES}
        self.assertEqual(allocation(data)['priority'], 'unchanged continuation')
        for key, change in [('lower95_pp', -.5), ('by_grid_pp', [0, 100]),
                            ('omit_own_range_pp', [0, 100]), ('omit_opposing_range_pp', [-5, 100])]:
            modified = deepcopy(data)
            modified['runner']['base']['stride'][key] = change
            self.assertEqual(allocation(modified)['priority'], 'matched experiment')
        # Noisy positive full-course gains can still hide a late decline.
        for seat in SIDES:
            for rate in RATES:
                data[seat][rate]['net_wins'] = dict(retained=20, midpoint_only=2, new_late=0)
        self.assertIn('runner pooled late decline', allocation(data)['reasons'])


if __name__ == '__main__':
    unittest.main()
