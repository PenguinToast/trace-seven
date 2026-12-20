"""No training labels or observations can cross held-out deal boundaries."""
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from recall_probe import SLOTS, crossfit, report


class RecallProbe(unittest.TestCase):
    def test_entire_test_fold_stays_outside_fit_and_normalization(self):
        groups = np.repeat(SLOTS, 3)
        rng = np.random.default_rng(694)
        x = rng.normal(size=(len(groups), 6))
        labels = rng.integers(2, size=(len(groups), 2))
        predictions = crossfit(groups, x, labels)
        changed = labels.copy()
        changed[groups == 0] = 1 - changed[groups == 0]
        x[groups == 0] += 1000
        after = crossfit(groups, x, changed)
        # Both slots share a fold. Altering one must not change the other.
        np.testing.assert_array_equal(predictions[groups == 95], after[groups == 95])

    def test_null_history_stays_paired_for_both_policies_and_tasks(self):
        data = {}
        rng = np.random.default_rng(42)
        for arm, n in (('a', 2), ('b', 3)):
            g = np.repeat(SLOTS, n)
            z = rng.normal(size=(len(g), 3))
            data[arm] = g, np.column_stack((z, z**2, z**2)), (z[:, :2] > 0).astype(float)
        results = report(data)
        self.assertEqual(results['recurrent_minus_reset'], [0, 0])
        self.assertEqual(results['paired95'], [[0, 0], [0, 0]])


if __name__ == '__main__':
    unittest.main()
