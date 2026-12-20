"""Synthetic E864 checks for the paired value diagnostic."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import matchup_error as screen


class MatchupError(unittest.TestCase):
    def test_shared_round_format_or_lane_offsets_are_not_matchup_signal(self):
        r, j, lane = np.indices((40, 430, 4))
        y = (r+(j >= 161)+lane) % 2
        p = np.stack((.25+.5*y, (lane % 2)*.5), axis=-1)
        summary = screen.summarize(y, p)
        for pair in summary['all'].values():
            for signal in pair.values():
                for contrast in signal.values():
                    self.assertEqual(contrast, dict(estimate=0., paired95=[0., 0.]))

    def test_cross_origin_pairs_and_stratified_weights(self):
        y = np.zeros((40, 430, 4))
        # Opposite origins disagree perfectly in Standard. Only B0
        # varies in Open along with the two A lanes.
        y[:, :161:2, :2] = 1
        y[:, 1:161:2, 2:] = 1
        y[:, 161::2, :3] = 1
        stats = screen.summarize(y, np.stack((y, np.full_like(y, .5)), axis=-1))
        first, second = np.var(y[0, :161, 0], ddof=1), np.var(y[0, 161:, 0], ddof=1)
        expected = (-161*first+269*second/2)/430
        self.assertAlmostEqual(stats['standard']['within']['raw']['matched']['estimate'], first)
        self.assertAlmostEqual(stats['open']['a']['raw']['matched']['estimate'], second)
        self.assertEqual(stats['open']['b']['raw']['matched']['estimate'], 0.)
        pooled = stats['all']['cross']
        self.assertAlmostEqual(pooled['raw']['matched']['estimate'], expected)
        self.assertAlmostEqual(pooled['corp']['removed']['estimate'], expected)
        self.assertEqual(pooled['corp']['matched']['estimate'], 0.)
        self.assertAlmostEqual(pooled['runner']['matched']['estimate'], expected)
        self.assertLess(abs(pooled['raw']['shuffled']['estimate']), .001)

    def test_resample_rounds_together_before_taking_differences(self):
        # Half the rounds have shared matchup signal, half have none.
        # The errors equal half the centered outcome in both formats.
        y = np.zeros((40, 430, 4))
        y[:20, ::2, :] = 1
        p = .25+.5*y
        stats = screen.summarize(y, np.stack((p, p), axis=-1))['all']['cross']
        interval = np.array(stats['raw']['matched']['paired95'])
        self.assertGreater(interval[1], interval[0])
        np.testing.assert_allclose(stats['corp']['removed']['paired95'], .75*interval)
        np.testing.assert_allclose(stats['runner']['minus_shuffled']['paired95'],
                                   .25*np.array(stats['raw']['minus_shuffled']['paired95']))


if __name__ == '__main__':
    unittest.main()
