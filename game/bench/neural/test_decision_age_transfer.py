"""E1111. Protect the pre-action clock and actor-only intervention."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import decision_age_transfer as study


def sequence(side, menus):
    return SimpleNamespace(rows=[(0, n, 0, 0, side) for n in menus],
                           advantages=np.arange(1., 1+len(menus)), returns=np.ones(len(menus)))


class AgeTests(unittest.TestCase):
    def test_prior_only_clock_and_fit_calibration(self):
        runner = sequence(1, [2, 1, 1, 3]*4 + [2, 1, 4])
        active, prior = study.voluntary_clock(runner.rows)
        np.testing.assert_array_equal(prior[active], np.arange(10))
        weights, info = study.fit_weights([[(runner, 16)]], 42)
        self.assertEqual(info['rows'], 2)
        self.assertAlmostEqual(sum(weights['age'].values()), 2.)
        self.assertAlmostEqual(weights['age'][id(runner), 18]/weights['age'][id(runner), 16],
                               np.sqrt(136/137))
        # Neither the outcome nor trailing unselected rows may change fit weights.
        runner.result = -1
        runner.rows.extend(sequence(1, [1]*13+[2]*200).rows)
        altered, _ = study.fit_weights([[(runner, 16)]], 42)
        self.assertEqual(altered, weights)

    def test_shuffled_control_changes_assignment_only_and_actor_is_isolated(self):
        runner = sequence(1, [1, 2, 4, 1]*6)
        corp = sequence(0, [2]*16)
        original = runner.advantages.copy()
        batches = [[(runner, 16), (corp, 0)], [(runner, 0)]]
        weights, info = study.fit_weights(batches, 11)
        self.assertEqual(weights, study.fit_weights(batches, 11)[0])
        self.assertEqual(sorted(weights['age'].values()), sorted(weights['shuffle'].values()))
        self.assertNotEqual(weights['age'], weights['shuffle'])
        self.assertEqual(info['rows'], 12)
        self.assertLess(info['ess'], 1)
        result = study.reweight(batches, weights['age'])
        self.assertIs(result[0][1][0], corp)
        trial = result[0][0][0]
        self.assertIs(trial, result[1][0][0])
        self.assertIs(trial.returns, runner.returns)
        self.assertIs(trial.rows, runner.rows)
        np.testing.assert_array_equal(runner.advantages, original)
        for i in range(len(original)):
            expected = info['scale']/np.sqrt(1+(i//4*2+i%4-1)/128) if i%4 in (1, 2) else 1.
            self.assertAlmostEqual(trial.advantages[i]/original[i], expected)

    def test_reject_missing_or_duplicate_rows(self):
        seq = sequence(1, [2, 2])
        with self.assertRaises(ValueError):
            study.fit_weights([[(seq, 0), (seq, 0)]], 2)
        with self.assertRaises(ValueError):
            study.fit_weights([[(sequence(0, [2]), 0)]], 2)
        with self.assertRaises(ValueError):
            study.reweight([[(seq, 0)]], {(id(seq), 0): 1.})


if __name__ == '__main__':
    unittest.main()
