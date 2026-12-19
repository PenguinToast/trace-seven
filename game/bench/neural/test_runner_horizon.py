"""CPU invariants for the E351 calibration, independent of archived weights."""
import math
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import runner_horizon as probe


def example():
    # The middle Runner observation is forced. It consumes no trace step.
    # The last voluntary Runner prediction is .5 and the result is a win.
    return dict(events=[[1, 2], [0, 3], [1, 1], [1, 4]], result=1, values=[0., -.5, .5],
                control=np.float32([.975, .975, 1.]), long=np.float32([.99, .99, 1.]))


class RunnerHorizon(unittest.TestCase):
    def test_exclusive_suffixes_and_singleton_value_loss(self):
        row = probe.measure(example())
        self.assertEqual((row['corp'], row['runner'], row['rows']), (1, 2, 3))
        self.assertAlmostEqual(row['gap95'], .05/3)
        self.assertAlmostEqual(row['gap98'], (.03+.02)/3)
        self.assertAlmostEqual(row['mse98'], (.99**2 + 1.49**2 + .5**2)/3)
        expected = (.99**2 + (1.49*.75)**2 + (.5*.75)**2)/3
        self.assertAlmostEqual(row['energy98'], expected)
        self.assertAlmostEqual(row['pooled_energy98'], 3*expected)

    def test_reject_wrong_outcome_or_clock(self):
        for edit in (dict(result=-1), dict(result=0), dict(values=[0., .5]),
                     dict(long=[.99, .98, 1]), dict(events=[[1, 2], [0, 3], [1, 2], [1, 4]])):
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                probe.measure(dict(example(), **edit))

    def test_game_weighting_and_loss_coefficient(self):
        short = probe.measure(example())
        long = probe.measure(dict(events=[[0, 2]] + [[1, 2]]*20, result=-1, values=[0.]*20,
                                  control=np.float32([-.95**k for k in reversed(range(20))]),
                                  long=np.float32([-.98**k for k in reversed(range(20))])))
        stats = probe.report({'a': [short]*probe.GAMES, 'b': [long]*probe.GAMES})
        base, other = (short['energy'+k] + long['energy'+k] for k in ('95', '98'))
        expected = math.sqrt(base/other)
        overall = stats['blocks']['all']['estimates']
        self.assertAlmostEqual(overall['weight'][0], expected)
        self.assertNotAlmostEqual(overall['pooled_weight'][0], expected)
        self.assertAlmostEqual(overall['scaled_rms_ratio'][0], stats['weight']/expected)
        # Both strata are constant. A bootstrap mixing games across updates
        # would report spurious sampling uncertainty for this construction.
        self.assertAlmostEqual(overall['weight'][1], overall['weight'][2])
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            probe.report({'a': [short]*(probe.GAMES-1)})


if __name__ == '__main__':
    unittest.main()
