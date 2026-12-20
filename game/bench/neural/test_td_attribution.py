"""E632. Check both clocks, action origins and signed cross terms."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from step_fit import WIDTH
from td_attribution import JUMPS, LAGS, attribute, decompose, fold, marginals, split_trace


class AttributionTest(unittest.TestCase):
    def test_lag_is_own_choices_and_replies_belong_to_the_credited_jump(self):
        # Five own jumps then terminal. Only jump 2 spans several replies.
        positions = [1, 2, 4, 8, 9, 11]
        delta = np.array([.5, -.3, .2, -.1, .4, .3])
        values = np.r_[0, np.cumsum(delta)[:-1]]
        got, mass = split_trace(values, 1., positions)
        expected = np.zeros((6, 3, 4))
        weights = np.zeros_like(expected)
        for i in range(6):
            for j in range(i, 6):
                lag = 0 if j == i else 1 if j-i <= 3 else 2
                group = [0, 1, 2, 0, 1, 3][j]
                expected[i, lag, group] += .8**(j-i)*delta[j]
                weights[i, lag, group] += .8**(j-i)
        np.testing.assert_allclose(got, expected, atol=1e-14)
        np.testing.assert_allclose(mass, weights, atol=1e-14)
        with self.assertRaisesRegex(ValueError, 'chronology'):
            split_trace([0, 0], 1, [1, 1])

    def test_keep_cross_phase_jumps_and_separate_interleaved_games(self):
        game = [0, 1, 0, 0, 0, 0, 0, 0]
        side = [0, 0, 1, 0, 1, 1, 0, 1]
        rows = np.column_stack([game, side, np.full(8, 2), [1, 0, 1, 0, 0, 0, 1, 1],
                                [1, -1, -1, 1, -1, -1, 1, -1]])
        phase = np.array([0, 0, 2, 1, 1, 1, 2, 0])
        values = np.array([0, -.2, 0, .2, 0, 0, .5, .1])
        features = np.zeros((16, WIDTH))
        features[1::2, 0] = 2
        tape = features, np.zeros(16), rows, values, np.arange(2), 'pin'
        grad, mass, rest = decompose(tape, phase)
        # Opposing choices after the final Corp move go in the terminal bucket.
        np.testing.assert_allclose(grad[0, 0, :, :, 0],
                                   [[0, .2, 0, 0], [0, 0, .8*.3, .8**2*.5], [0, 0, 0, 0]])
        np.testing.assert_allclose(grad[1, 0, 0, :, 0], [0, 0, 0, .8])
        np.testing.assert_allclose(grad[0, 1, 0, :, 0], [0, 0, 0, -1.1])
        np.testing.assert_allclose(mass[:, :, 0].sum(2), [[1, 1], [1, 0]])
        self.assertAlmostEqual(rest[0, 0, 0], -.3-.8*.5+.5)

    def test_correlated_components_can_cancel_in_both_statistics(self):
        parts = np.array([[[1., 1.], [1., -3.]], [[1., 0.], [1., 2.]]])
        similarity, agreement, gap = attribute(parts)
        self.assertAlmostEqual(similarity, 0)
        np.testing.assert_allclose(agreement, [.375, -.375])
        np.testing.assert_allclose(gap, [-.25, 1.25])
        for x, y in zip((similarity, agreement, gap), attribute(parts[::-1]), strict=True):
            np.testing.assert_allclose(x, y)
        np.testing.assert_allclose(attribute(parts[:, :1]+parts[:, 1:])[2], [1])

    def test_each_partition_recovers_the_total_despite_cancellation(self):
        main = np.zeros((2, 3, 4, WIDTH))
        main[:, 0, 0, :2] = [[1., 1.], [1., 0.]]
        main[:, 2, 3, :2] = [[1., -3.], [1., 2.]]
        summary = fold(main, np.zeros((2, WIDTH)))
        mass = np.zeros((3, 4))
        mass[0, 0], mass[2, 3] = 2., .8**4
        terms = marginals(summary, mass)
        self.assertAlmostEqual(terms['terminal']['gap_share'], 1.25)
        self.assertAlmostEqual(terms['four_plus']['exposure_share'], .8**4/(2+.8**4))
        for names in (LAGS, JUMPS):
            for key, value in [('exposure_share', 1.), ('gap_share', 1.), ('agreement', summary['main'])]:
                self.assertAlmostEqual(sum(terms[n][key] for n in names), value)


if __name__ == '__main__':
    unittest.main()
