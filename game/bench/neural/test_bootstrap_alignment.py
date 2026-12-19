"""Actor timing, terminal boundaries and prediction controls for E531."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bootstrap_alignment as probe


class Bootstrap(unittest.TestCase):
    def test_two_future_forecasts_are_own_voluntary_only_and_pad_at_terminal(self):
        data = np.zeros((6, len(probe.FIELDS)))
        data[:, 1] = [1, 0, 1, 1, 0, 1]
        data[:, 2] = [3, 2, 1, 2, 2, 2]
        data[:, 3] = [2, 4, 5, 6, 2, 4]
        data[:, 4] = [1, -1, 1, 1, -1, 1]
        data[:, 5] = [.1, -.7, -.8, .4, .8, -.2]
        data[:, 8] = .001
        rows = probe.series(data, 1)
        np.testing.assert_allclose(rows[:, 3:6], [[.1, .4, -.2], [.4, -.2, 1], [-.2, 1, 1]])
        np.testing.assert_array_equal(rows[:, 8], [1, 0, 0])
        effects = probe.credit(rows)
        np.testing.assert_allclose(effects['shifted'], [.36*(-.2)+.64-.1, 1-.4, 1+.2])
        np.testing.assert_allclose(effects['shift'], [-.12, .24, 0.])
        data[0, 0] = 1
        with self.assertRaisesRegex(ValueError, 'mixed games'):
            probe.series(data, 1)

    def test_holdout_outcomes_cannot_change_the_predictor(self):
        # Independent, orthogonal values with the training result equal to v2.
        rows = np.zeros((8, 9))
        rows[:, 3:6] = np.array(list(np.ndindex(2, 2, 2))) * 2 - 1
        rows[:, 6] = rows[:, 5]
        test = rows.copy()
        test[:, 6] *= -1
        losses = probe.losses(rows, test)
        np.testing.assert_allclose(losses['both'], 1.)
        np.testing.assert_allclose(losses['add_second'], .75)
        np.testing.assert_allclose(losses['add_first'], 0., atol=1e-14)
