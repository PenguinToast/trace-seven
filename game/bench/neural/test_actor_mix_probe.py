import json
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_mix_probe as probe
from learning import Sequence, credit


class ActorMixProbeTest(unittest.TestCase):
    def test_runner_clock_skips_forced_and_opposing_rows(self):
        # Include a forced final observation and a large forced value swing.
        events = [[0, 3], [1, 2], [1, 1], [0, 2], [1, 7], [1, 1]]
        values = [.2, -.9, .55, .96]
        seq = Sequence([[0, menu] for seat, menu in events if seat], -1,
                       [(0., value, None) for value in values])
        game = dict(i=0, events=events, values=values, result=-1)
        for lam, key in ((.95, 'control'), (.98, 'long')):
            credit(seq, .8, lam)
            game[key] = seq.returns.tolist()
        runner, = probe.rows(json.dumps(game).encode(), False)
        x = probe.sample([runner, runner])
        np.testing.assert_array_equal(x.old[:2], seq.advantages[[0, 2]])
        np.testing.assert_array_equal(x.later, [1, 0, 1, 0])
        np.testing.assert_array_equal(x.mix(0., 1.), x.old)
        np.testing.assert_array_equal(x.mix(1., 1.)[:2], np.array([-1.2, -1.55], np.float32))
        game['control'][0] += .01
        with self.assertRaisesRegex(ValueError, 'clock'):
            list(probe.rows(json.dumps(game).encode(), False))

    def test_score_weights_and_fixed_calibration(self):
        v = np.array([.5, 0., -.2])
        w = np.array([1., 0., .01])
        x = probe.sample([(v, 1, w), (-v, -1, w)])
        # Known .8 trace with no forced prompts. A single gain is fitted on
        # weighted energies, never the observed sign or the holdout RMS.
        a = np.array([.108, .76, 1.2])
        mixed = .95*a + .05*(1-v)
        gain = round(float(np.sqrt((w @ a**2)/(w @ mixed**2))), 3)
        self.assertEqual(x.calibrate(), gain)
        self.assertAlmostEqual(probe.describe(x, gain)['rms_ratio'], 1., places=3)
        holdout = probe.sample([(v, -1, w), (-v, 1, w)])
        record = probe.describe(holdout, gain)
        self.assertEqual(record['gain'], gain)
        self.assertNotEqual(record['gain'], holdout.calibrate())
        self.assertEqual(record['by_later_choices']['0-19']['choices'], 6)
        self.assertEqual(record['rms_ratio95'], [record['rms_ratio']]*2)

    def test_no_signal_or_invalid_input_is_rejected(self):
        g = (np.array([.5]), 1, np.zeros(1))
        with self.assertRaisesRegex(ValueError, 'signal'):
            probe.sample([g, g]).calibrate()
        with self.assertRaisesRegex(ValueError, 'rows'):
            probe.sample([g, (np.array([np.nan]), 1, np.ones(1))])


if __name__ == '__main__':
    unittest.main()
