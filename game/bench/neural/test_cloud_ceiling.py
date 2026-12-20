"""Check how much hypothetical overlap the two-learner clock permits."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cloud_ceiling import Step, elapsed


class Gates(unittest.TestCase):
    def test_optimizer_is_serial_and_refills_need_current_weights(self):
        steps = [Step(0, 2, 1, 1, 0, 6)] * 4
        # Saves at 10, 16, 22 and 28. Account for each lane's shutdown.
        self.assertEqual(elapsed(steps, [0, 0]), 28)
        self.assertEqual(elapsed(steps, [9, 1]), 31)
        self.assertEqual(elapsed(steps, [0, 0], learner=0), 10)

    def test_relaxing_refill_still_leaves_two_in_flight_collectors(self):
        steps = [Step(0, 1, 2, 1, 2, 1)] * 4
        # Actual next wave starts at 7 and 8. Earliest possible with
        # stale weights is 4 and 5, when the two verifier slots free up.
        self.assertEqual(elapsed(steps, [0, 0]), 15)
        self.assertEqual(elapsed(steps, [0, 0], remove_refill=True), 12)
        for invalid in (dict(collector=-.1), dict(learner=1.1), dict(passes=0)):
            with self.assertRaises(ValueError):
                elapsed(steps, [0, 0], **invalid)


if __name__ == '__main__':
    unittest.main()
