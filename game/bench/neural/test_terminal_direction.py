import unittest
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from terminal_direction import ARMS, score


class TerminalDirectionTest(unittest.TestCase):
    def test_matchup_aliases_and_both_streams_stay_out_of_the_training_direction(self):
        # With an orthogonal feature per registration, no held-out target
        # can be reached from a training gradient, even for repeated slots.
        ids = np.tile([0, 1, 2, 3, 4, 3, 5, 6, 7, 8, 9], 2)
        x = np.eye(10)[ids]
        result = score(ids, np.stack([x, -x, 2*x], axis=1), x, draws=30)
        for row in result.values():
            np.testing.assert_array_equal(row['by_fold'], 0)
            np.testing.assert_array_equal(row['paired95'], 0)

    def test_scaling_and_whole_game_weights(self):
        ids = np.tile([0, 1, 2, 3, 4, 3, 5, 6, 7, 8, 9], 2)
        x = np.ones((len(ids), 1))
        result = score(ids, np.stack([x, 2*x, -x], axis=1), (ids+1)[:, None], draws=40)
        self.assertAlmostEqual(result[ARMS[0]]['estimate'], (ids+1).mean())
        np.testing.assert_array_equal(result[ARMS[1]]['paired95'], 0)
        self.assertAlmostEqual(result[ARMS[2]]['diff'], -2*(ids+1).mean())
        self.assertLess(result[ARMS[2]]['paired95'][1], 0.)


if __name__ == '__main__':
    unittest.main()
